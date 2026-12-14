//! Observable source ownership, conflict and path rules across generations.
use super::{tests::fixture, *};
use crate::output::Action;
use std::fs;

fn input(root: &Path, name: &str, bytes: &[u8]) -> String {
    let path = root.join(name);
    fs::write(&path, bytes).unwrap();
    crate::project_paths::normalize_path(path.to_str().unwrap()).unwrap()
}
fn write(project: &Project) {
    let changes = preview(project).unwrap();
    let report = commit(&changes, project).unwrap();
    assert!(
        report.success,
        "{:?}",
        report
            .files
            .iter()
            .find(|f| f.outcome == output::Outcome::Failed)
    );
}

#[test]
fn copied_sources_refresh_untouched_copies_and_require_a_decision_for_divergent_edits() {
    let (folder, mut p) = fixture();
    let origin = input(folder.path(), "custom_board.c", b"original");
    p.targets[1].board_source = SourceConfig {
        builtin: None,
        mode: SourceMode::ExternalCopy,
        path: origin.clone(),
    };
    p.algorithms[3].source = SourceConfig {
        builtin: None,
        mode: SourceMode::ExternalCopy,
        path: input(folder.path(), "control.c", b"original"),
    };
    let header = input(folder.path(), "my board.h", b"original");
    p.targets[1].custom_files.push(CustomFile {
        source_path: header.clone(),
        directory: "custom/驱动".into(),
    });
    let project_path = folder.path().join("board.json");
    crate::project_file::save(&project_path, &p).unwrap();
    let p = crate::project_file::load(&project_path).unwrap();
    let target = Path::new(&p.dsp_output).join("target_2");
    let pairs = [
        (origin.as_str(), "board/c6655_board.c"),
        (
            p.algorithms[3].source.path.as_str(),
            "instances/controller/controller_algorithm.c",
        ),
        (header.as_str(), "custom/驱动/my board.h"),
    ];
    write(&p);
    for (source, dest) in pairs {
        assert_eq!(fs::read(target.join(dest)).unwrap(), b"original");
        fs::write(source, b"revision 2\r\n\xff").unwrap();
    }
    write(&p);
    for (_, dest) in pairs {
        assert_eq!(fs::read(target.join(dest)).unwrap(), b"revision 2\r\n\xff");
        fs::write(target.join(dest), b"local").unwrap();
    }
    write(&p);
    for (source, dest) in pairs {
        assert_eq!(fs::read(target.join(dest)).unwrap(), b"local");
        fs::write(source, b"revision 3").unwrap();
    }
    let mut changes = preview(&p).unwrap();
    assert!(commit(&changes, &p).is_err());
    for (_, dest) in pairs {
        let f = changes
            .files
            .iter_mut()
            .find(|f| f.candidate.path == target.join(dest))
            .unwrap();
        assert_eq!(f.action, Action::Decide);
        f.action = Action::Keep;
    }
    assert!(commit(&changes, &p).unwrap().success);
    write(&p);
    fs::remove_file(&origin).unwrap();
    assert!(preview(&p).is_err());
    assert_eq!(fs::read(target.join(pairs[0].1)).unwrap(), b"local");
}

#[test]
fn manual_entry_retains_interfaces_and_relinquishes_existing_implementations() {
    let (_dir, mut p) = fixture();
    write(&p);
    let target = Path::new(&p.dsp_output).join("target_2");
    p.targets[1].board_source.select(SourceMode::Manual);
    p.algorithms[3].source.select(SourceMode::Manual);
    let entries = [
        "board/c6655_board.c",
        "instances/controller/controller_algorithm.c",
    ];
    for entry in entries {
        fs::write(target.join(entry), b"local").unwrap();
    }
    write(&p);
    let list = fs::read_to_string(target.join("sources.json")).unwrap();
    let ownership = fs::read_to_string(target.join(".pil-manifest.json")).unwrap();
    for entry in entries {
        assert!(!list.contains(entry) && !ownership.contains(entry));
        assert_eq!(fs::read(target.join(entry)).unwrap(), b"local");
        assert!(target.join(entry).with_extension("h").is_file());
        fs::remove_file(target.join(entry)).unwrap();
    }
    write(&p);
    for entry in entries {
        assert!(!target.join(entry).exists());
    }
}

#[test]
fn custom_destinations_are_isolated_and_cannot_shadow_generated_resources() {
    let (folder, mut p) = fixture();
    let source = input(folder.path(), "pil_main.c", b"extra");
    for target in &mut p.targets[..2] {
        target.custom_files.push(CustomFile {
            source_path: source.clone(),
            directory: "custom".into(),
        });
    }
    for bad in [
        "project",
        "PROJECT",
        "../other",
        "C:\\tmp",
        "\\network",
        "custom/../board",
        ".pil-archive",
        "custom/.pil-manifest.json",
        "sources.json",
        "custom/NUL",
    ] {
        p.targets[1].custom_files[0].directory = bad.into();
        assert!(content_preview(&p).is_err(), "{bad}");
    }
    p.targets[1].custom_files[0].directory = ".".into();
    p.targets[1].custom_files.push(CustomFile {
        source_path: source.clone(),
        directory: "platform".into(),
    });
    write(&p);
    let root = Path::new(&p.dsp_output);
    for name in [
        "target_1/custom/pil_main.c",
        "target_2/pil_main.c",
        "target_2/platform/pil_main.c",
    ] {
        assert_eq!(fs::read(root.join(name)).unwrap(), b"extra");
    }
    let list: Vec<String> =
        serde_json::from_slice(&fs::read(root.join("target_2/sources.json")).unwrap()).unwrap();
    assert!(
        list.contains(&"pil_main.c".to_owned()) && list.contains(&"platform/pil_main.c".to_owned())
    );
    p.targets[1].custom_files.clear();
    let mut changes = preview(&p).unwrap();
    for f in &mut changes.files {
        if f.choices.contains(&Action::Archive) {
            f.action = Action::Archive;
        }
    }
    assert!(commit(&changes, &p).unwrap().success);
    assert!(!root.join("target_2/platform/pil_main.c").exists());
    assert!(root.join("target_1/custom/pil_main.c").exists());
    assert_eq!(fs::read(source).unwrap(), b"extra");
}

#[test]
fn old_reference_is_readable_but_cannot_be_copied_without_selection() {
    let (folder, mut p) = fixture();
    p.algorithms[0].source = SourceConfig {
        builtin: None,
        mode: SourceMode::ExternalReference,
        path: input(folder.path(), "old.c", b"outside"),
    };
    let file = folder.path().join("old.json");
    crate::project_file::save(&file, &p).unwrap();
    let mut reopened = crate::project_file::load(&file).unwrap();
    assert!(content_preview(&reopened).is_err());
    reopened.algorithms[0]
        .source
        .select(SourceMode::ExternalCopy);
    assert!(content_preview(&reopened).is_ok());
}

#[test]
fn builtin_selection_roundtrips_and_missing_implementations_never_fall_back() {
    let (folder, mut p) = fixture();
    let file = folder.path().join("builtins.json");
    crate::project_file::save(&file, &p).unwrap();
    let legacy = crate::project_file::load(&file).unwrap();
    let original = build(&legacy).unwrap().candidates;

    p.targets[1].board_source.builtin = Some("som_tl665xf".into());
    p.algorithms[3].source.builtin = Some("zero_output".into());
    crate::project_file::save(&file, &p).unwrap();
    let mut loaded = crate::project_file::load(&file).unwrap();
    assert_eq!(loaded.targets[1].board_source, p.targets[1].board_source);
    assert_eq!(loaded.algorithms[3].source, p.algorithms[3].source);
    assert_eq!(build(&loaded).unwrap().candidates, original);

    loaded.targets[1].board_source.builtin = Some("unavailable".into());
    assert!(content_preview(&loaded).is_err());
    loaded.targets[1].board_source.select(SourceMode::Manual);
    assert!(content_preview(&loaded).is_ok());
    loaded.algorithms[3].source.builtin = Some("som_tl665xf".into());
    assert!(content_preview(&loaded).is_err());
}
