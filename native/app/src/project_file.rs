//! V5 project files: structural integrity and atomic persistence, not device validation.
use crate::model::{Id, Project};
use crate::project_paths::normalize_path;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, io::Write, path::Path};

const FORMAT_VERSION: u32 = 5;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document<T> {
    format_version: u32,
    project: T,
}

pub struct LoadedProject {
    pub project: Project,
    pub hash_changed: bool,
}
#[cfg(test)]
pub fn load(path: &Path) -> Result<Project, String> {
    load_status(path).map(|loaded| loaded.project)
}
pub fn load_status(path: &Path) -> Result<LoadedProject, String> {
    check_path(path)?;
    let bytes = fs::read(path).map_err(|error| format!("无法读取项目文件：{error}"))?;
    let document: Document<Project> = serde_json::from_slice(&bytes)
        .map_err(|error| format!("项目文件不是有效的 V5 JSON：{error}"))?;
    if document.format_version != FORMAT_VERSION {
        return Err(format!(
            "仅支持 V5 项目文件，当前文件版本为 {}。",
            document.format_version
        ));
    }
    validate_structure(&document.project)?;
    let mut project = document.project;
    let hash_changed = crate::interface::refresh_hashes(&mut project);
    Ok(LoadedProject {
        project,
        hash_changed,
    })
}

pub fn save(path: &Path, project: &Project) -> Result<(), String> {
    check_path(path)?;
    // Finish validation and encoding before touching the destination directory.
    let bytes = encode(project)?;
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temporary = tempfile::Builder::new()
        .prefix(".simbridge-")
        .suffix(".tmp")
        .tempfile_in(directory)
        .map_err(|error| format!("无法创建项目临时文件：{error}"))?;
    temporary
        .write_all(&bytes)
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(|error| format!("无法写入项目文件：{error}"))?;
    // tempfile uses rename on Unix and MoveFileExW(REPLACE_EXISTING) on Windows.
    // The old file is never removed or moved away before replacement succeeds.
    temporary
        .persist(path)
        .map_err(|error| format!("无法替换项目文件，原文件未改动：{}", error.error))?;
    Ok(())
}

fn encode(project: &Project) -> Result<Vec<u8>, String> {
    validate_structure(project)?;
    let mut project = project.clone();
    crate::interface::refresh_hashes(&mut project);
    let mut bytes = serde_json::to_vec_pretty(&Document {
        format_version: FORMAT_VERSION,
        project,
    })
    .map_err(|error| format!("无法编码项目文件：{error}"))?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn check_path(path: &Path) -> Result<(), String> {
    if path.file_name().is_none() {
        return Err("请选择项目文件路径。".into());
    }
    if path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("mat"))
    {
        return Err("V5 仅使用 JSON 项目文件，不支持旧版 MAT 文件。".into());
    }
    Ok(())
}

fn validate_structure(project: &Project) -> Result<(), String> {
    check_stored_path(&project.dsp_output, "DSP 输出目录")?;
    check_stored_path(&project.sfun_output, "S-Function 输出目录")?;
    let mut targets = HashSet::new();
    for target in &project.targets {
        check_id(&mut targets, target.id, "板卡")?;
        let mut peripherals = HashSet::new();
        for peripheral in &target.peripherals {
            check_id(&mut peripherals, peripheral.id, "同一板卡内的外设")?;
        }
    }
    let mut algorithms = HashSet::new();
    let mut bound = HashSet::new();
    for algorithm in &project.algorithms {
        check_id(&mut algorithms, algorithm.id, "算法")?;
        check_stored_path(&algorithm.source_path, "算法源码路径")?;
        if !algorithm.sample_time.is_finite() {
            return Err(format!(
                "算法“{}”的采样周期必须是有限数值。",
                algorithm.name
            ));
        }
        if let Some(id) = algorithm.io_device_id {
            if project.io_device(id).is_none() || !bound.insert(id) {
                return Err(format!(
                    "算法“{}”的通信设备引用无效或已被占用。",
                    algorithm.name
                ));
            }
        }
    }
    let mut devices = HashSet::new();
    for device in &project.io_devices {
        check_id(&mut devices, device.id, "IoDevice")?;
        if let Some(target_id) = device.target_id {
            if project.target(target_id).is_none() {
                return Err(format!("IoDevice“{}”引用的板卡不存在。", device.name));
            }
        }
        if let Some(peripheral_id) = device.peripheral_id {
            if device
                .target_id
                .and_then(|target| project.peripheral(target, peripheral_id))
                .is_none()
            {
                return Err(format!(
                    "IoDevice“{}”引用的外设不属于所选板卡。",
                    device.name
                ));
            }
        }
    }
    Ok(())
}

fn check_id(ids: &mut HashSet<Id>, id: Id, label: &str) -> Result<(), String> {
    if id == 0 || !ids.insert(id) {
        return Err(format!("{label}编号必须非零且唯一。"));
    }
    Ok(())
}

fn check_stored_path(value: &str, label: &str) -> Result<(), String> {
    let normalized = normalize_path(value).map_err(|error| format!("{label}：{error}"))?;
    if normalized != value {
        return Err(format!("{label}必须使用规范化的绝对路径。"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn project() -> Project {
        let target = Target {
            id: 1,
            name: "控制板".into(),
            kind: TargetKind::F28377D,
            package: "未完成".into(),
            abi: String::new(),
            peripherals: vec![Peripheral {
                id: 1,
                name: "网络".into(),
                settings: PeripheralSettings::W5300(Network {
                    mac: "待配置".into(),
                    ip: String::new(),
                    subnet: String::new(),
                    gateway: String::new(),
                }),
            }],
        };
        let mut second_target = target.clone();
        second_target.id = 2;
        second_target.kind = TargetKind::C6655;
        let device = IoDevice {
            id: 1,
            name: "通信".into(),
            target_id: Some(1),
            peripheral_id: Some(1),
            channel: Channel::W5300Tcp { socket: 0, port: 0 },
        };
        let algorithm = Algorithm {
            id: 1,
            name: "电流环".into(),
            generated_name: String::new(),
            interface_hash: 0,
            io_device_id: Some(1),
            sample_time: -0.25,
            payload_limit: 0,
            source_mode: SourceMode::ExternalReference,
            source_path: String::new(),
            inputs: vec![Variable {
                name: String::new(),
                data_type: VariableType::Single,
                dimension: 0,
            }],
            outputs: vec![],
        };
        Project {
            name: "未完成项目".into(),
            dsp_output: String::new(),
            sfun_output: String::new(),
            targets: vec![target, second_target],
            algorithms: vec![algorithm],
            io_devices: vec![device],
        }
    }

    #[test]
    fn roundtrip_preserves_incomplete_values_and_independent_id_domains() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("工程.json");
        let mut draft = project();
        save(&path, &draft).unwrap();
        assert_eq!(load(&path).unwrap(), draft);
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(json["format_version"], 5);
        draft.io_devices[0].peripheral_id = None;
        save(&path, &draft).unwrap();
        assert_eq!(load(&path).unwrap(), draft);
        draft.io_devices[0].target_id = None;
        draft.io_devices[0].channel = Channel::Unassigned;
        save(&path, &draft).unwrap();
        assert_eq!(load(&path).unwrap(), draft);
    }

    #[test]
    fn interface_change_on_disk_is_refreshed_and_marked_for_save() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("mixed.json");
        let draft = crate::demo::project();
        save(&path, &draft).unwrap();
        let loaded = load_status(&path).unwrap();
        assert!(!loaded.hash_changed);
        assert_ne!(loaded.project.algorithms[0].interface_hash, 0);
        let mut json: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        json["project"]["algorithms"][0]["inputs"][0]["dimension"] = 2.into();
        fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
        let changed = load_status(&path).unwrap();
        assert!(changed.hash_changed);
        assert_ne!(
            changed.project.algorithms[0].interface_hash,
            loaded.project.algorithms[0].interface_hash
        );
    }

    #[test]
    fn rejects_other_versions_mat_and_unknown_configuration_fields() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("工程.json");
        save(&path, &project()).unwrap();
        let original: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        for version in [0, 4, 6] {
            let mut json = original.clone();
            json["format_version"] = version.into();
            fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
            assert!(load(&path).is_err());
        }
        let mut json = original;
        json["project"]["unsupported_setting"] = true.into();
        fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
        assert!(load(&path).is_err());
        let mat = directory.path().join("legacy.MAT");
        fs::write(&mat, b"MATLAB 5.0 MAT-file").unwrap();
        assert!(load(&mat).is_err());
        assert!(save(&mat, &project()).is_err());
        assert_eq!(fs::read(&mat).unwrap(), b"MATLAB 5.0 MAT-file");
    }

    #[test]
    fn rejects_invalid_identity_and_references_on_read_and_write() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("工程.json");
        let mut invalid = Vec::new();
        let mut draft = project();
        draft.targets[0].id = 0;
        invalid.push(draft);
        let mut draft = project();
        draft.targets[1].id = 1;
        invalid.push(draft);
        let mut draft = project();
        let duplicate = draft.targets[0].peripherals[0].clone();
        draft.targets[0].peripherals.push(duplicate);
        invalid.push(draft);
        let mut draft = project();
        draft.algorithms.push(draft.algorithms[0].clone());
        invalid.push(draft);
        let mut draft = project();
        draft.io_devices[0].target_id = Some(99);
        invalid.push(draft);
        let mut draft = project();
        draft.io_devices[0].peripheral_id = Some(99);
        invalid.push(draft);
        let mut draft = project();
        draft.io_devices[0].target_id = None;
        invalid.push(draft);
        for draft in invalid {
            assert!(save(&path, &draft).is_err());
            let json = serde_json::json!({"format_version": 5, "project": draft});
            fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
            assert!(load(&path).is_err());
        }
    }

    #[test]
    fn stores_canonical_nonexistent_paths_but_rejects_relative_or_placeholder_paths() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("工程.json");
        let mut draft = project();
        draft.dsp_output =
            normalize_path(directory.path().join("new-output").to_str().unwrap()).unwrap();
        draft.sfun_output = draft.dsp_output.clone();
        draft.algorithms[0].source_path =
            normalize_path(directory.path().join("new.c").to_str().unwrap()).unwrap();
        save(&path, &draft).unwrap();
        assert_eq!(load(&path).unwrap(), draft);
        let original = fs::read(&path).unwrap();
        for invalid in [
            "generated/dsp",
            "~/output",
            "%USERPROFILE%/output",
            "$HOME/output",
            "${HOME}/output",
        ] {
            draft.dsp_output = invalid.into();
            assert!(save(&path, &draft).is_err());
            assert_eq!(fs::read(&path).unwrap(), original);
        }
    }

    #[test]
    fn failed_save_preserves_existing_file_and_leaves_no_temporary_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("工程.json");
        save(&path, &project()).unwrap();
        let original = fs::read(&path).unwrap();
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut draft = project();
            draft.algorithms[0].sample_time = value;
            assert!(save(&path, &draft).is_err());
            assert_eq!(fs::read(&path).unwrap(), original);
        }
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn failed_replacement_preserves_destination_directory() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("occupied.json");
        fs::create_dir(&destination).unwrap();
        let sentinel = destination.join("existing");
        fs::write(&sentinel, b"keep").unwrap();
        assert!(save(&destination, &project()).is_err());
        assert_eq!(fs::read(&sentinel).unwrap(), b"keep");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn locked_windows_file_is_preserved_when_replacement_fails() {
        use std::os::windows::fs::OpenOptionsExt;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("工程.json");
        save(&path, &project()).unwrap();
        let original = fs::read(&path).unwrap();
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        let mut changed = project();
        changed.name = "不应保存".into();
        assert!(save(&path, &changed).is_err());
        drop(lock);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}
