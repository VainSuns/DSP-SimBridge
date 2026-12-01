//! Canonical absolute paths shared by field editing and project persistence.
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

/// Normalize user-entered absolute paths without requiring the final file to exist.
/// Stored paths must already have this form; loading never rewrites configuration.
pub fn normalize_path(value: &str) -> Result<String, String> {
    if value.is_empty() {
        return Ok(String::new());
    }
    if value.starts_with('~') || contains_placeholder(value) || value.contains('\0') {
        return Err("路径不能包含环境变量、占位符、~ 或空字符。".into());
    }
    let path = Path::new(value);
    if !path.is_absolute() {
        return Err("路径必须是绝对路径。".into());
    }
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            _ => normalized.push(component.as_os_str()),
        }
    }
    let mut ancestor = normalized.as_path();
    let mut suffix = Vec::new();
    let canonical = loop {
        match fs::canonicalize(ancestor) {
            Ok(canonical) => break canonical,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let Some(name) = ancestor.file_name() else {
                    return Err(format!("无法规范化路径：{error}"));
                };
                suffix.push(name.to_owned());
                ancestor = ancestor
                    .parent()
                    .ok_or_else(|| "无法确定路径根目录。".to_owned())?;
            }
            Err(error) => return Err(format!("无法规范化路径：{error}")),
        }
    };
    #[cfg(windows)]
    let canonical = {
        // std returns extended-length paths; project files use ordinary Win32 paths.
        let text = canonical
            .to_str()
            .ok_or_else(|| "路径包含无法编码的字符。".to_owned())?;
        if let Some(unc) = text.strip_prefix("\\\\?\\UNC\\") {
            PathBuf::from(format!("\\\\{unc}"))
        } else if let Some(local) = text.strip_prefix("\\\\?\\") {
            PathBuf::from(local)
        } else {
            canonical
        }
    };
    let mut canonical = canonical;
    canonical.extend(suffix.into_iter().rev());
    canonical
        .into_os_string()
        .into_string()
        .map_err(|_| "路径包含无法编码的字符。".into())
}

fn contains_placeholder(value: &str) -> bool {
    for (position, character) in value.char_indices() {
        let rest = &value[position + character.len_utf8()..];
        if character == '%' && rest.find('%').is_some_and(|end| end > 0) {
            return true;
        }
        if character == '$' {
            if rest.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
                return true;
            }
            if rest
                .strip_prefix('{')
                .and_then(|text| text.find('}'))
                .is_some_and(|end| end > 0)
            {
                return true;
            }
        }
    }
    false
}
