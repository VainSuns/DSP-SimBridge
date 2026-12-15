//! Source admission and target-relative destinations shared by editing and generation.
pub mod builtins;
pub mod init;

use crate::{model::CustomFile, project_paths::normalize_path};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn input_path(value: &str, allow_header: bool) -> Result<PathBuf, String> {
    if value.is_empty() {
        return Err("请选择源码文件。".into());
    }
    let path = Path::new(value);
    if normalize_path(value).as_deref() != Ok(value) {
        return Err(format!("源码路径无效：{value}"));
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if !(ext.eq_ignore_ascii_case("c") || allow_header && ext.eq_ignore_ascii_case("h")) {
        return Err(if allow_header {
            "请选择 .c 或 .h 文件。"
        } else {
            "请选择 .c 文件。"
        }
        .to_owned());
    }
    if !fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && !m.file_type().is_symlink()) {
        return Err(format!("找不到可用的源码文件：{value}"));
    }
    fs::File::open(path).map_err(|e| format!("无法读取 {value}：{e}"))?;
    Ok(path.to_path_buf())
}

// Apply exactly the same rules on subsequent reads of the output manifest.
// Reject drive prefixes, Windows alternate streams, device names and aliases.
pub fn valid_component(name: &str) -> bool {
    if name.is_empty()
        || name.starts_with('.')
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|ch| ch.is_control() || r#"<>:"/\|?*"#.contains(ch))
    {
        return false;
    }
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) && !["COM", "LPT"].iter().any(|prefix| {
        base.strip_prefix(prefix)
            .is_some_and(|s| s.chars().count() == 1 && "123456789¹²³".contains(s))
    })
}

#[derive(Clone, Debug)]
pub struct ResolvedCustomFile {
    pub input: PathBuf,
    pub relative: PathBuf,
    pub init: Option<crate::model::InitFunction>,
}

pub fn resolve_custom(file: &CustomFile) -> Result<ResolvedCustomFile, String> {
    let input = input_path(&file.source_path, true)?;
    let name = input
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| valid_component(s))
        .ok_or("文件名无效。")?;
    let directory = file.directory.replace('\\', "/");
    let mut relative = PathBuf::new();
    if directory != "." {
        if directory.starts_with('/') || directory.is_empty() {
            return Err("请填写相对目录，根目录用 . 表示。".into());
        }
        for part in directory.trim_end_matches('/').split('/') {
            if !valid_component(part) {
                return Err(format!("无效的目标目录：{directory}"));
            }
            relative.push(part);
        }
    }
    relative.push(name);
    Ok(ResolvedCustomFile {
        input,
        relative,
        init: file.init.clone(),
    })
}
