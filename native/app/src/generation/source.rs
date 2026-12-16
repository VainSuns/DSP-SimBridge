//! Render a single user entry or an exact byte-for-byte custom copy.
use super::*;
use crate::{output::SourceOrigin, sources};

// Device resolution has admitted the input paths. Recheck the bytes at commit.
pub(super) fn external(path: &Path, result: &mut Build) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("无法读取 {}：{e}", path.display()))?;
    if let Some(previous) = result.dependencies.iter().find(|d| d.path == path) {
        if previous.bytes != bytes {
            return Err("外部源码在预览期间发生变化。".into());
        }
    } else {
        result.dependencies.push(Dependency {
            path: path.to_owned(),
            bytes: bytes.clone(),
        });
    }
    Ok(bytes)
}

pub(super) fn entry(
    result: &mut Build,
    source: &SourceConfig,
    path: PathBuf,
    owner: &str,
    id: Option<Id>,
    builtin: impl FnOnce() -> Result<String, String>,
) -> Result<(), String> {
    let bytes = match source.mode {
        SourceMode::Manual => return Ok(()),
        SourceMode::GeneratedExample => normalized(&builtin()?).into_bytes(),
        SourceMode::ExternalCopy => external(Path::new(&source.path), result)?,
        SourceMode::ExternalReference => return Err("请重新选择源码来源。".into()),
    };
    result.candidates.push(Candidate {
        path,
        category: Category::User,
        owner: owner.into(),
        algorithm_id: id,
        bytes,
        origin: Some(if id.is_some() {
            SourceOrigin::Algorithm(source.mode)
        } else {
            SourceOrigin::Board(source.mode)
        }),
    });
    Ok(())
}

pub(super) fn custom(
    result: &mut Build,
    root: &Path,
    files: &[sources::ResolvedCustomFile],
) -> Result<(), String> {
    for file in files {
        let path = root.join(&file.relative);
        let bytes = external(&file.input, result)?;
        if let Some(init) = &file.init {
            init.verify(&file.input, &bytes)?;
        }
        result.candidates.push(Candidate {
            path,
            category: Category::User,
            owner: "自定义文件".into(),
            algorithm_id: None,
            bytes,
            origin: Some(SourceOrigin::Custom(file.init.clone())),
        });
    }
    Ok(())
}
