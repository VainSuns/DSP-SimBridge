use super::*;
pub(super) fn fixture() -> (tempfile::TempDir, Project) {
    let directory = tempfile::tempdir().unwrap();
    let mut project = crate::demo::project();
    project.dsp_output = directory.path().join("dsp").to_string_lossy().into_owned();
    project.sfun_output = directory.path().join("sfun").to_string_lossy().into_owned();
    (directory, project)
}

#[test]
fn content_preview_needs_no_output_paths_and_writes_only_after_preparation() {
    let (directory, configured) = fixture();
    let mut project = configured.clone();
    project.dsp_output.clear();
    project.sfun_output.clear();
    assert!(
        validate(&project)
            .iter()
            .all(|issue| issue.severity != Severity::Error)
    );
    let content = content_preview(&project).unwrap();
    assert!(content.is_content_only());
    assert!(
        content
            .files
            .iter()
            .all(|file| !file.candidate.path.is_absolute())
    );
    assert!(prepare_write(&content, &project).is_err());
    assert!(commit(&content, &configured).is_err());
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);

    project.dsp_output = "invalid output".into();
    project.sfun_output = "invalid output".into();
    assert_eq!(
        content_preview(&project).unwrap().files[0].candidate,
        content.files[0].candidate
    );
    assert!(prepare_write(&content, &project).is_err());
    assert!(content.matches_project(&configured));
    let ready = prepare_write(&content, &configured).unwrap();
    assert!(!ready.is_content_only());
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
    assert_eq!(ready.files.len(), content.files.len());
    for (view, write) in content.files.iter().zip(&ready.files) {
        assert_eq!(view.candidate.bytes, write.candidate.bytes);
    }
    assert!(commit(&ready, &configured).unwrap().success);
}

#[test]
fn changed_algorithm_or_source_invalidates_content_before_write() {
    let (directory, mut project) = fixture();
    let source = directory.path().join("user.c");
    std::fs::write(&source, b"/* original */").unwrap();
    project.algorithms[0].source.mode = SourceMode::ExternalCopy;
    project.algorithms[0].source.path =
        crate::project_paths::normalize_path(&source.to_string_lossy()).unwrap();
    let content = content_preview(&project).unwrap();
    let mut changed = project.clone();
    changed.algorithms[0].sample_time *= 2.;
    assert!(!content.matches_project(&changed));
    assert!(prepare_write(&content, &changed).is_err());
    std::fs::write(&source, b"/* edited after preview */").unwrap();
    assert!(prepare_write(&content, &project).is_err());
    assert!(!Path::new(&project.dsp_output).exists());
    assert!(!Path::new(&project.sfun_output).exists());
}
#[test]
fn multi_board_generation_is_deterministic_and_isolated() {
    let (_directory, project) = fixture();
    let build = build(&project).unwrap();
    assert_eq!(build, super::build(&project).unwrap());
    for candidate in &build.candidates {
        let text = String::from_utf8_lossy(&candidate.bytes);
        assert!(
            !text.contains("@NAME@") && !text.contains("@MACRO@") && !text.contains("@TYPED@"),
            "{}",
            candidate.path.display()
        );
        assert!(!text.as_bytes().windows(2).any(|w| w == b"\r\n"));
    }
    assert!(
        build
            .candidates
            .iter()
            .any(|c| c.path.ends_with("instances/current_loop/current_loop_io.c"))
    );
    assert!(
        build
            .candidates
            .iter()
            .any(|c| c.path.ends_with("current_loop/current_loop_sfun.c"))
    );
}
#[test]
fn generation_preserves_user_files_and_invalidates_changed_output() {
    let (_directory, project) = fixture();
    let first = preview(&project).unwrap();
    let report = commit(&first, &project).unwrap();
    assert!(report.success);
    let protected = first
        .files
        .iter()
        .find(|f| f.candidate.category == Category::User)
        .unwrap()
        .candidate
        .path
        .clone();
    std::fs::write(&protected, b"/* user algorithm */\n").unwrap();
    let second = preview(&project).unwrap();
    assert_eq!(
        second
            .files
            .iter()
            .find(|f| f.candidate.path == protected)
            .unwrap()
            .action,
        output::Action::Keep
    );
    assert!(commit(&second, &project).unwrap().success);
    assert_eq!(
        std::fs::read(&protected).unwrap(),
        b"/* user algorithm */\n"
    );
    let stale = preview(&project).unwrap();
    let generated = stale
        .files
        .iter()
        .find(|f| f.candidate.category == Category::Generated)
        .unwrap()
        .candidate
        .path
        .clone();
    std::fs::write(&generated, b"changed after preview").unwrap();
    assert!(commit(&stale, &project).is_err());
    assert_eq!(std::fs::read(&generated).unwrap(), b"changed after preview");
}
#[test]
fn external_sources_have_exact_bytes_and_are_snapshot_dependencies() {
    let (directory, mut project) = fixture();
    let path = directory.path().join("external.c");
    let bytes = b"/* external \xff */\r\n";
    std::fs::write(&path, bytes).unwrap();
    project.algorithms[0].source.mode = SourceMode::ExternalCopy;
    project.algorithms[0].source.path =
        crate::project_paths::normalize_path(&path.to_string_lossy()).unwrap();
    let copy = build(&project).unwrap();
    assert!(copy.candidates.iter().any(|f| f.bytes == bytes));
    assert!(
        commit(&preview(&project).unwrap(), &project)
            .unwrap()
            .success
    );
    let snapshot = preview(&project).unwrap();
    std::fs::write(&path, b"changed").unwrap();
    assert!(commit(&snapshot, &project).is_err());
    project.algorithms[0].source.select(SourceMode::Manual);
    let manual = build(&project).unwrap();
    assert!(manual.dependencies.is_empty());
    assert!(!manual.candidates.iter().any(|f| {
        f.path
            .ends_with("instances/current_loop/current_loop_algorithm.c")
    }));
    let manifest = manual
        .candidates
        .iter()
        .find(|f| f.path.ends_with("target_1/sources.json"))
        .unwrap();
    let sources: Vec<String> = serde_json::from_slice(&manifest.bytes).unwrap();
    assert!(sources.iter().all(|s| Path::new(s).is_relative()));
    assert!(
        !sources
            .iter()
            .any(|path| path == "instances/current_loop/current_loop_algorithm.c")
    );
    // Manual import detaches the previous implementation without deleting it.
    assert!(
        commit(&preview(&project).unwrap(), &project)
            .unwrap()
            .success
    );
    assert_eq!(
        std::fs::read(
            Path::new(&project.dsp_output)
                .join("target_1/instances/current_loop/current_loop_algorithm.c")
        )
        .unwrap(),
        bytes
    );
}

// Host S-Function lifecycle only; no DSP driver or target code is compiled.
#[test]
fn generated_host_sci_retains_existing_lifecycle_and_error_contract() {
    use std::process::Command;
    assert!(
        Command::new("gcc")
            .arg("--version")
            .output()
            .expect("Host C 行为测试需要 PATH 中的 gcc")
            .status
            .success()
    );
    let (directory, mut project) = fixture();
    let mut algorithm = project.algorithms[2].clone();
    algorithm.generated_name = "axis_alpha".into();
    algorithm.inputs = vec![Variable {
        name: "input_value".into(),
        data_type: VariableType::Uint16,
        dimension: 1,
    }];
    algorithm.outputs = vec![Variable {
        name: "output_value".into(),
        data_type: VariableType::Uint16,
        dimension: 1,
    }];
    project.algorithms = vec![algorithm];
    if let PeripheralSettings::Sci(serial) = &mut project.targets[0].peripherals[1].settings {
        serial.baud = 115200;
    }
    let preview = preview(&project).unwrap();
    assert!(commit(&preview, &project).unwrap().success);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let support = root.join("tests/app/support/sci_host");
    let generated = PathBuf::from(&project.sfun_output).join("axis_alpha");
    // Match the unchanged MATLAB-era fixture's requested transport and timeout settings.
    std::fs::write(generated.join("axis_alpha_sfun_user_config.h"),
        "#define CONNECT_TIMEOUT_MS 100u\n#define STEP_TIMEOUT_MS 100u\n#define TERMINATE_TIMEOUT_MS 50u\n").unwrap();
    let exe = directory.path().join(if cfg!(windows) {
        "sci-fixture.exe"
    } else {
        "sci-fixture"
    });
    let compilation = Command::new("gcc")
        .args([
            "-std=c11",
            "-DMATLAB_MEX_FILE",
            "-Wall",
            "-Wextra",
            "-Wno-unused-function",
        ])
        .arg(format!("-I{}", support.display()))
        .arg(format!("-I{}", generated.display()))
        .arg(format!("-I{}", root.join("simulink").display()))
        .arg(support.join("sci_sfun_host_fixture.c"))
        .arg(support.join("sci_sfun_host_serial.c"))
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        compilation.status.success(),
        "{}",
        String::from_utf8_lossy(&compilation.stderr)
    );
    let run = Command::new(exe).output().unwrap();
    assert!(
        run.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
}

#[cfg(windows)]
#[test]
fn failed_file_commit_reports_completed_and_unattempted_files() {
    use output::{Action, Candidate, Outcome};
    let (_directory, project) = fixture();
    let folder = Path::new(&project.dsp_output).join("target_1");
    std::fs::create_dir_all(&folder).unwrap();
    let blocked = folder.join("blocked.c");
    std::fs::write(&blocked, b"original").unwrap();
    let build = Build {
        candidates: ["first.c", "blocked.c", "last.c"]
            .into_iter()
            .map(|name| Candidate {
                origin: None,
                path: folder.join(name),
                category: Category::Generated,
                owner: "project".into(),
                algorithm_id: None,
                bytes: b"generated".to_vec(),
            })
            .collect(),
        dependencies: Vec::new(),
    };
    let mut snapshot = output::prepare(&project, build.clone(), false).unwrap();
    *snapshot.approve_adoption() = true;
    snapshot.files[1].action = Action::Replace;
    let mut permissions = std::fs::metadata(&blocked).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&blocked, permissions).unwrap();
    let result = output::commit(&snapshot, &project, &build);
    let mut permissions = std::fs::metadata(&blocked).unwrap().permissions();
    permissions.set_readonly(false);
    std::fs::set_permissions(&blocked, permissions).unwrap();
    let report = result.unwrap();
    assert!(!report.success);
    assert_eq!(
        report
            .files
            .iter()
            .map(|f| f.outcome.clone())
            .collect::<Vec<_>>(),
        vec![Outcome::Created, Outcome::Failed, Outcome::NotAttempted]
    );
    assert_eq!(std::fs::read(&blocked).unwrap(), b"original");
    assert!(!folder.join("last.c").exists());
    assert!(report.temporary_files_remaining.is_empty());
    assert!(std::fs::read_dir(&folder).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".simbridge-")
    }));
}

#[test]
fn write_preparation_checks_generated_subdirectories_without_writing() {
    let (_directory, mut project) = fixture();
    project.algorithms.truncate(1);
    let board = PathBuf::from(&project.dsp_output).join("target_1");
    std::fs::create_dir_all(&board).unwrap();
    let blocked = board.join("core");
    std::fs::write(&blocked, b"user file").unwrap();
    assert!(
        validate(&project)
            .iter()
            .all(|issue| issue.severity != Severity::Error)
    );
    let content = content_preview(&project).unwrap();
    assert!(
        prepare_write(&content, &project)
            .unwrap_err()
            .contains("core")
    );
    assert_eq!(std::fs::read(&blocked).unwrap(), b"user file");
    assert!(!Path::new(&project.sfun_output).exists());
    std::fs::remove_file(&blocked).unwrap();
    let sfun = PathBuf::from(&project.sfun_output);
    std::fs::create_dir_all(&sfun).unwrap();
    std::fs::write(sfun.join("current_loop"), b"another user file").unwrap();
    assert!(
        prepare_write(&content, &project)
            .unwrap_err()
            .contains("current_loop")
    );
    assert!(!board.join("core").exists());
}
#[test]
fn distinct_c_prefixes_remain_valid_and_mac_uses_resolved_octets() {
    let (_directory, mut project) = fixture();
    project.algorithms.truncate(2);
    project.algorithms[0].generated_name = "foo_B_ar".into();
    project.algorithms[1].generated_name = "foo_bar".into();
    if let PeripheralSettings::W5300(network) = &mut project.targets[0].peripherals[0].settings {
        network.mac = "  00-08-dC-01-02-03  ".into();
    }
    let generated = build(&project).unwrap();
    let text = generated
        .candidates
        .iter()
        .find(|file| file.path.ends_with("project/pil_project.c"))
        .unwrap();
    assert!(
        String::from_utf8_lossy(&text.bytes).contains("0x00u, 0x08u, 0xDCu, 0x01u, 0x02u, 0x03u")
    );
    let first = generated
        .candidates
        .iter()
        .find(|file| {
            file.path
                .ends_with("instances/foo_B_ar/foo_B_ar_algorithm.h")
        })
        .unwrap();
    let second = generated
        .candidates
        .iter()
        .find(|file| file.path.ends_with("instances/foo_bar/foo_bar_algorithm.h"))
        .unwrap();
    assert!(String::from_utf8_lossy(&first.bytes).contains("FooBAr_OnStep"));
    assert!(String::from_utf8_lossy(&second.bytes).contains("FooBar_OnStep"));
}
fn directory_alias(alias: &Path, target: &Path) {
    #[cfg(windows)]
    {
        let output = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(alias)
            .arg(target)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, alias).unwrap();
}
#[test]
fn generation_rejects_redirected_algorithm_output_directory() {
    let (_directory, mut project) = fixture();
    project.algorithms.truncate(1);
    let sfun = PathBuf::from(&project.sfun_output);
    let private = sfun.join("private");
    std::fs::create_dir_all(&private).unwrap();
    let original = private.join("current_loop_sfun.c");
    std::fs::write(&original, b"private user source").unwrap();
    let alias = sfun.join("current_loop");
    directory_alias(&alias, &private);
    let result = build(&project);
    std::fs::remove_dir(&alias).unwrap();
    assert!(result.is_err());
    assert_eq!(std::fs::read(&original).unwrap(), b"private user source");
}
#[test]
fn changed_directory_identity_invalidates_missing_file_snapshot() {
    let (directory, project) = fixture();
    let alias = Path::new(&project.dsp_output).join("target_1");
    std::fs::create_dir_all(alias.parent().unwrap()).unwrap();
    let private = directory.path().join("private");
    let candidate = Candidate {
        origin: None,
        path: alias.join("generated.c"),
        category: Category::Generated,
        owner: "project".into(),
        algorithm_id: None,
        bytes: b"generated".to_vec(),
    };
    let build = Build {
        candidates: vec![candidate],
        dependencies: Vec::new(),
    };
    let mut snapshot = output::prepare(&project, build.clone(), false).unwrap();
    *snapshot.approve_adoption() = true;
    std::fs::create_dir(&private).unwrap();
    directory_alias(&alias, &private);
    let result = output::commit(&snapshot, &project, &build);
    std::fs::remove_dir(&alias).unwrap();
    assert!(result.is_err());
    assert!(!private.join("generated.c").exists());
}

#[test]
fn shared_w5300_device_is_emitted_once_only_for_used_network_transports() {
    for indexes in [&[0][..], &[1][..], &[0, 1][..], &[2][..]] {
        let (_directory, mut project) = fixture();
        project.algorithms = indexes
            .iter()
            .map(|&i| project.algorithms[i].clone())
            .collect();
        let snapshot = preview(&project).unwrap();
        assert!(commit(&snapshot, &project).unwrap().success);
        let dsp = PathBuf::from(&project.dsp_output).join("target_1");
        let sources: Vec<String> =
            serde_json::from_slice(&std::fs::read(dsp.join("sources.json")).unwrap()).unwrap();
        let expected = usize::from(indexes.contains(&0) || indexes.contains(&1));
        assert_eq!(
            sources
                .iter()
                .filter(|path| *path == "w5300/f28377d_w5300_device.c")
                .count(),
            expected
        );
        assert_eq!(
            dsp.join("w5300/f28377d_w5300_device.h").exists(),
            expected == 1
        );
        assert_eq!(
            dsp.join("w5300/f28377d_w5300_device.c").exists(),
            expected == 1
        );
    }
}
