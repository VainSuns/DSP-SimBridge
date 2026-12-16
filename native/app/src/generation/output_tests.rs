//! End-to-end output behaviour. No target execution or UI is involved.
use super::*;
use crate::output::Action;
use std::fs;

fn generated() -> (tempfile::TempDir, Project) {
    let (dir, project) = super::tests::fixture();
    let result = commit(&preview(&project).unwrap(), &project).unwrap();
    assert!(
        result.success,
        "{:?}",
        result
            .files
            .iter()
            .find(|r| r.outcome == output::Outcome::Failed)
    );
    (dir, project)
}

fn archived(root: &Path, relative: &str, bytes: &[u8]) -> bool {
    fs::read_dir(root.join(".pil-archive"))
        .unwrap()
        .flatten()
        .any(|batch| fs::read(batch.path().join(relative)).as_deref().ok() == Some(bytes))
}

#[test]
fn rebind_preserves_implementation_and_rebuilds_only_the_adapter() {
    let (_dir, mut p) = generated();
    let root = PathBuf::from(&p.dsp_output);
    let from = "target_1/instances/current_loop/current_loop_algorithm.c";
    let to = "target_2/instances/current_loop/current_loop_algorithm.c";
    let custom = b"/* tuned control loop */";
    fs::write(root.join(from), custom).unwrap();
    p.io_devices[0].target_id = Some(2);
    p.io_devices[0].peripheral_id = Some(21);
    p.io_devices[0].channel = Channel::NdkUdp { port: 6000 };
    let mut changes = preview(&p).unwrap();
    assert!(commit(&changes, &p).is_err());
    assert!(!root.join(to).exists());
    for file in &mut changes.files {
        if file.choices.contains(&Action::Migrate) {
            file.action = Action::Migrate;
        }
        if file.choices.contains(&Action::Archive) {
            file.action = Action::Archive;
        }
    }
    assert!(commit(&changes, &p).unwrap().success);
    assert_eq!(fs::read(root.join(to)).unwrap(), custom);
    assert!(!root.join(from).exists());
    assert!(archived(&root, from, custom));
    assert!(
        fs::read_to_string(root.join("target_2/instances/current_loop/current_loop_config.c"))
            .unwrap()
            .contains("c6655_ndk_udp.h")
    );
    assert!(commit(&preview(&p).unwrap(), &p).unwrap().success);
    assert_eq!(fs::read(root.join(to)).unwrap(), custom);
}

#[test]
fn cleanup_of_last_algorithm_keeps_board_and_unknown_files_and_rechecks_changes() {
    let (_dir, mut p) = generated();
    let root = PathBuf::from(&p.dsp_output);
    let board = root.join("target_2/board/c6655_board.c");
    let foreign = root.join("target_2/instances/controller/filter.c");
    let user = "target_2/instances/controller/controller_algorithm.c";
    fs::write(&board, b"board").unwrap();
    fs::write(&foreign, b"private").unwrap();
    fs::write(root.join(user), b"implementation").unwrap();
    p.algorithms.clear();
    let approve = |mut changes: Preview| {
        for f in &mut changes.files {
            if f.choices.contains(&Action::Archive) {
                f.action = Action::Archive;
            }
        }
        changes
    };
    let changes = approve(cleanup_preview(&p).unwrap());
    fs::write(root.join(user), b"last edit").unwrap();
    assert!(commit(&changes, &p).is_err());
    assert!(root.join("target_2/project/pil_main.c").exists());
    let changes = approve(cleanup_preview(&p).unwrap());
    assert!(changes.unknown().contains(&foreign));
    assert!(commit(&changes, &p).unwrap().success);
    assert_eq!(fs::read(board).unwrap(), b"board");
    assert_eq!(fs::read(foreign).unwrap(), b"private");
    assert!(archived(&root, user, b"last edit"));
    assert!(!root.join("target_2/project/pil_main.c").exists());
    assert!(
        !Path::new(&p.sfun_output)
            .join("controller/controller_sfun.c")
            .exists()
    );
}

#[test]
fn kept_generated_edits_do_not_become_the_new_baseline() {
    let (_dir, p) = generated();
    let root = PathBuf::from(&p.dsp_output);
    let relative = "target_2/project/c6655.cfg";
    fs::write(root.join(relative), b"hand edited").unwrap();
    for choice in [Action::Keep, Action::Replace] {
        let mut changes = preview(&p).unwrap();
        assert!(commit(&changes, &p).is_err());
        changes
            .files
            .iter_mut()
            .find(|f| f.candidate.path == root.join(relative))
            .unwrap()
            .action = choice;
        assert!(commit(&changes, &p).unwrap().success);
    }
    assert!(archived(&root, relative, b"hand edited"));
    assert_ne!(fs::read(root.join(relative)).unwrap(), b"hand edited");
}

#[test]
fn foreign_or_broken_ownership_never_authorizes_cleanup() {
    let (_dir, mut p) = generated();
    let root = PathBuf::from(&p.dsp_output);
    p.algorithms.clear();
    let mut other = p.clone();
    other.project_id = uuid::Uuid::new_v4().to_string();
    assert!(cleanup_preview(&other).is_err());
    let list = root.join("target_2/.pil-manifest.json");
    fs::write(&list, b"{}").unwrap();
    assert!(cleanup_preview(&p).is_err());
    assert!(root.join("target_2/project/pil_main.c").exists());
}

#[test]
fn keeping_a_retired_target_never_replays_its_algorithm_over_new_edits() {
    let (_dir, mut p) = generated();
    let dsp = PathBuf::from(&p.dsp_output);
    let old = dsp.join("target_3/instances/observer/observer_algorithm.c");
    let new = dsp.join("target_2/instances/observer/observer_algorithm.c");
    fs::write(&old, b"previous board").unwrap();
    p.targets.retain(|t| t.id != 3);
    let device = p.io_devices.iter_mut().find(|d| d.id == 106).unwrap();
    device.target_id = Some(2);
    device.peripheral_id = Some(21);
    device.channel = Channel::NdkUdp { port: 6001 };
    let mut first = preview(&p).unwrap();
    for file in &mut first.files {
        if file.choices.contains(&Action::Migrate) {
            file.action = Action::Migrate;
        }
    }
    assert!(commit(&first, &p).unwrap().success);
    assert_eq!(fs::read(&new).unwrap(), b"previous board");
    fs::write(&new, b"new board").unwrap();
    assert!(commit(&preview(&p).unwrap(), &p).unwrap().success);
    assert_eq!(fs::read(&new).unwrap(), b"new board");
    assert_eq!(fs::read(&old).unwrap(), b"previous board");
}

#[test]
fn existing_board_code_requires_adoption_and_is_archived_before_replacement() {
    let (_dir, p) = super::tests::fixture();
    let root = PathBuf::from(&p.dsp_output);
    let relative = "target_2/board/c6655_board.c";
    let board = root.join(relative);
    fs::create_dir_all(board.parent().unwrap()).unwrap();
    fs::write(&board, b"user BSP").unwrap();
    let mut first = preview(&p).unwrap();
    assert!(commit(&first, &p).is_err());
    *first.approve_adoption() = true;
    assert!(commit(&first, &p).unwrap().success);
    assert_eq!(fs::read(&board).unwrap(), b"user BSP");
    let mut changes = preview(&p).unwrap();
    changes
        .files
        .iter_mut()
        .find(|f| f.candidate.path == board)
        .unwrap()
        .action = Action::Replace;
    assert!(commit(&changes, &p).unwrap().success);
    assert!(archived(&root, relative, b"user BSP"));
    assert_ne!(fs::read(board).unwrap(), b"user BSP");
}

#[test]
fn ccs_metadata_is_scoped_and_portable() {
    let (_tmp, mut p) = super::tests::fixture();
    let root = Path::new(&p.dsp_output);
    let target = root.join("target_2");
    let first = target_preview(&p, 2).unwrap();
    assert!(
        first
            .files
            .iter()
            .all(|f| f.candidate.path.starts_with(&target))
    );
    assert!(target_commit(&p, 2, &first).unwrap().success);
    let xml = fs::read_to_string(target.join(".cproject")).unwrap();
    assert_eq!(xml.matches("PIL_TARGET_C6655").count(), 2);
    assert_eq!(xml.matches("packages/ti/posix/ccs").count(), 2);
    assert!(!xml.contains("PILTest") && !xml.contains("bios_mcsdk"));
    assert!(!Path::new(&p.sfun_output).exists());
    let index = fs::read(target.join(".pil-manifest.json")).unwrap();
    let third = target_preview(&p, 3).unwrap();
    assert!(target_commit(&p, 3, &third).unwrap().success);
    assert_eq!(fs::read(target.join(".pil-manifest.json")).unwrap(), index);
    assert!(
        target_preview(&p, 2)
            .unwrap()
            .files
            .iter()
            .all(|f| f.action == Action::Skip)
    );
    p.targets[1].ccs.name = "../bad".into();
    assert!(target_preview(&p, 2).is_err());
    assert!(target_preview(&p, 3).is_ok());
}
#[test]
fn ccs_conflicts_keep_or_archive_and_recheck() {
    let (_tmp, mut p) = generated();
    let root = PathBuf::from(&p.dsp_output);
    let path = root.join("target_2/.project");
    let find = |v: &Preview| {
        v.files
            .iter()
            .position(|f| f.candidate.path == path)
            .unwrap()
    };
    let base = fs::read_to_string(&path).unwrap();
    let local = base.replace("<comment></comment>", "<comment>local</comment>");
    assert_ne!(base, local);
    fs::write(&path, &local).unwrap();
    let v = target_preview(&p, 2).unwrap();
    assert_eq!(v.files[find(&v)].action, Action::Keep);
    assert!(target_commit(&p, 2, &v).unwrap().success);
    p.targets[1].ccs.name = "Drive".into();
    let mut v = target_preview(&p, 2).unwrap();
    let ix = find(&v);
    assert_eq!(v.files[ix].action, Action::Decide);
    assert!(target_commit(&p, 2, &v).is_err());
    v.files[ix].action = Action::Replace;
    fs::write(&path, "concurrent").unwrap();
    assert!(target_commit(&p, 2, &v).is_err());
    fs::write(&path, &local).unwrap();
    assert!(target_commit(&p, 2, &v).unwrap().success);
    assert!(archived(&root, "target_2/.project", local.as_bytes()));
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("<name>Drive</name>")
    );
    assert_eq!(
        crate::ccs::xml_digest(br#"<r a="1" b="2"/>"#),
        crate::ccs::xml_digest(b"<r b=\"2\" a=\"1\">\n</r>")
    );
}
#[test]
fn scoped_generation_requires_adoption_and_preserves_host() {
    let (_tmp, p) = super::tests::fixture();
    let root = Path::new(&p.dsp_output).join("target_2");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join(".project"), "user").unwrap();
    let mut v = target_preview(&p, 2).unwrap();
    assert!(!v.adoption().is_empty());
    assert!(target_commit(&p, 2, &v).is_err());
    *v.approve_adoption() = true;
    v.files
        .iter_mut()
        .find(|f| f.candidate.path.ends_with(".project"))
        .unwrap()
        .action = Action::Keep;
    assert!(target_commit(&p, 2, &v).unwrap().success);
    assert_eq!(fs::read(root.join(".project")).unwrap(), b"user");
    assert!(!Path::new(&p.sfun_output).exists());
}

#[test]
fn combined_scope_preserves_other_targets_and_host_manifests() {
    let (_tmp, p) = super::tests::fixture();
    for id in [1, 2, 3, 1] {
        let preview = combined_preview(&p, id).unwrap();
        assert!(
            preview
                .files
                .iter()
                .any(|f| f.candidate.path.extension().is_some_and(|x| x == "m"))
        );
        assert!(combined_commit(&p, id, &preview).unwrap().success);
    }
    let full = preview(&p).unwrap();
    assert!(full.adoption().is_empty());
    assert!(
        full.files
            .iter()
            .all(|f| matches!(f.action, Action::Skip | Action::Keep))
    );
}

#[test]
fn cpu1_ram_project_and_source_only_mode() {
    let (_tmp, mut p) = super::tests::fixture();
    for abi in ["eabi", "coffabi"] {
        p.targets[0].abi = abi.into();
        let plan = target_preview(&p, 1).unwrap();
        let text = |path: &str| {
            let entry = plan
                .files
                .iter()
                .find(|f| f.candidate.path.ends_with(path))
                .unwrap();
            String::from_utf8_lossy(&entry.candidate.bytes)
        };
        let xml = text(".cproject");
        assert_eq!(xml.matches(&format!("compilerID.ABI.{abi}\"")).count(), 2);
        assert!(xml.contains("device_support/f2837xd"));
        assert!(text("main.c").contains("Pil_Run(&g_current_loop)"));
        assert!(text("sources.json").contains("project/ram_start.c"));
        assert!(text(crate::ccs::CPU1_CMD).contains("GS_DATA"));
        assert!(text("compiler.opt").contains(&format!("--abi={abi}")));
    }
    p.targets[0].ccs.enabled = false;
    let plan = target_preview(&p, 1).unwrap();
    assert!(
        !plan
            .files
            .iter()
            .any(|f| f.candidate.owner == "CCS" || f.candidate.path.ends_with("main.c"))
    );
    assert!(
        plan.files
            .iter()
            .any(|f| f.candidate.path.ends_with("compiler.opt"))
    );
}

#[test]
fn flash_and_custom_cmd_round_trip_and_conflict_protection() {
    let (dir, mut p) = super::tests::fixture();
    let input = dir.path().join("user link.CMD");
    let source = b"/* initial */\r\nMEMORY {}\r\n";
    fs::write(&input, source).unwrap();
    let target = &mut p.targets[0];
    target.ccs.flash = true;
    target.ccs.custom_cmd =
        Some(crate::project_paths::normalize_path(input.to_str().unwrap()).unwrap());
    let file = dir.path().join("flash.json");
    crate::project_file::save(&file, &p).unwrap();
    let mut p = crate::project_file::load(&file).unwrap();
    let root = Path::new(&p.dsp_output).join("target_1");
    let dest = root.join(crate::ccs::CPU1_CMD);
    let before = target_preview(&p, 1).unwrap();
    fs::write(&input, b"changed").unwrap();
    assert!(target_commit(&p, 1, &before).is_err());
    assert!(!dest.exists());
    fs::write(&input, source).unwrap();
    let plan = target_preview(&p, 1).unwrap();
    assert!(target_commit(&p, 1, &plan).unwrap().success);
    assert_eq!(fs::read(&dest).unwrap(), source);
    let xml = fs::read_to_string(root.join(".cproject")).unwrap();
    assert_eq!(xml.matches("value=\"_FLASH\"").count(), 2);
    assert!(
        fs::read_to_string(root.join("compiler.opt"))
            .unwrap()
            .contains("--define=_FLASH")
    );
    fs::write(&input, b"edited externally").unwrap();
    let plan = target_preview(&p, 1).unwrap();
    assert_eq!(
        plan.files
            .iter()
            .find(|f| f.candidate.path == dest)
            .unwrap()
            .action,
        Action::Replace
    );
    assert!(target_commit(&p, 1, &plan).unwrap().success);
    fs::write(&dest, b"edited locally").unwrap();
    fs::write(&input, b"edited again").unwrap();
    let mut plan = target_preview(&p, 1).unwrap();
    let cmd = plan
        .files
        .iter_mut()
        .find(|f| f.candidate.path == dest)
        .unwrap();
    assert_eq!(cmd.action, Action::Decide);
    cmd.action = Action::Replace;
    assert!(target_commit(&p, 1, &plan).unwrap().success);
    assert_eq!(fs::read(&dest).unwrap(), b"edited again");
    assert!(archived(
        Path::new(&p.dsp_output),
        "target_1/linker/F28377D_cpu1.cmd",
        b"edited locally"
    ));
    p.targets[0].ccs.custom_cmd = None;
    let plan = target_preview(&p, 1).unwrap();
    assert!(target_commit(&p, 1, &plan).unwrap().success);
    assert!(fs::read_to_string(&dest).unwrap().contains("0x080000"));
    p.targets[0].ccs.flash = false;
    let plan = target_preview(&p, 1).unwrap();
    assert!(target_commit(&p, 1, &plan).unwrap().success);
    assert!(
        !fs::read_to_string(root.join(".cproject"))
            .unwrap()
            .contains("_FLASH")
    );
    assert!(fs::read_to_string(&dest).unwrap().contains("GS_CODE"));
    assert_eq!(fs::read(&input).unwrap(), b"edited again");
    for invalid in [
        String::new(),
        file.display().to_string(),
        dest.display().to_string(),
    ] {
        p.targets[0].ccs.custom_cmd = Some(invalid);
        assert!(target_preview(&p, 1).is_err());
    }
}

#[test]
fn cpu1_legacy_cmd_is_removed_only_when_unmodified() {
    for modified in [false, true] {
        let (_dir, p) = super::tests::fixture();
        let mut build = target_build(&p, 1, false).unwrap();
        let root = Path::new(&p.dsp_output).join("target_1");
        let old = root.join("linker/ram.cmd");
        build
            .candidates
            .iter_mut()
            .find(|c| c.path == root.join(crate::ccs::CPU1_CMD))
            .unwrap()
            .path = old.clone();
        let first = output::target_preview(&p, build.clone(), 1).unwrap();
        assert!(output::commit(&first, &p, &build).unwrap().success);
        if modified {
            fs::write(&old, b"local layout").unwrap();
        }
        let mut next = target_preview(&p, 1).unwrap();
        let stale = next
            .files
            .iter_mut()
            .find(|f| f.candidate.path == old)
            .unwrap();
        if modified {
            assert_eq!(stale.action, Action::Decide);
            stale.action = Action::Archive;
        } else {
            assert_eq!(stale.action, Action::Remove);
        }
        assert!(target_commit(&p, 1, &next).unwrap().success);
        assert!(!old.exists());
        assert!(root.join(crate::ccs::CPU1_CMD).is_file());
    }
}
