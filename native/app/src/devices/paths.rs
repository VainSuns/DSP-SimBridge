use crate::{model::*, project_paths::normalize_path};
use std::{fs, path::Path};

pub(super) fn validate_outputs(project: &Project, issues: &mut Vec<Issue>) {
    for (key, path) in [
        ("dsp_output", &project.dsp_output),
        ("sfun_output", &project.sfun_output),
    ] {
        if path.is_empty() {
            super::error(issues, Selection::Generation, key, "请选择输出目录。");
            continue;
        }
        if normalize_path(path).as_deref() != Ok(path.as_str()) {
            super::error(
                issues,
                Selection::Generation,
                key,
                "输出目录须为规范化的绝对路径。",
            );
            continue;
        }
        let path = Path::new(path);
        let mut parent = path;
        while !parent.exists() {
            let Some(next) = parent.parent() else {
                break;
            };
            parent = next;
        }
        if !parent.is_dir() {
            super::error(
                issues,
                Selection::Generation,
                key,
                "输出目录或其父路径被文件占用。",
            );
        } else if !cfg!(windows)
            && fs::metadata(parent).is_ok_and(|meta| meta.permissions().readonly())
        {
            super::error(issues, Selection::Generation, key, "输出目录只读。");
        } else if path.is_dir() {
            match fs::read_dir(path) {
                Ok(mut entries) => {
                    if entries.next().is_some() {
                        issues.push(Issue {
                            severity: Severity::Warning,
                            selection: Selection::Generation,
                            field: key,
                            message: "输出目录非空，请在预览中核对现有文件。".into(),
                        });
                    }
                }
                Err(_) => super::error(issues, Selection::Generation, key, "无法读取输出目录。"),
            }
        }
    }
    if !project.dsp_output.is_empty() && !project.sfun_output.is_empty() {
        let mut a = project.dsp_output.replace('\\', "/");
        let mut b = project.sfun_output.replace('\\', "/");
        if cfg!(windows) {
            a = a.to_lowercase();
            b = b.to_lowercase();
        }
        if a == b
            || a.starts_with(&(b.trim_end_matches('/').to_owned() + "/"))
            || b.starts_with(&(a.trim_end_matches('/').to_owned() + "/"))
        {
            super::error(
                issues,
                Selection::Generation,
                "dsp_output",
                "DSP 与 S-Function 输出目录不能相同或互相包含。",
            );
        }
    }
}

pub(super) fn validate_source(algorithm: &Algorithm, issues: &mut Vec<Issue>) {
    let selection = Selection::Algorithm(algorithm.id);
    if algorithm.source_mode == SourceMode::GeneratedExample {
        if !algorithm.source_path.is_empty() {
            super::error(
                issues,
                selection,
                "source_path",
                "生成示例模式不能指定外部源码。",
            );
        }
        return;
    }
    if let Err(message) = validate_external_source_path(&algorithm.source_path) {
        super::error(issues, selection, "source_path", &message);
    }
}

/// The shared external-source admission rules used by validation and generation.
pub fn validate_external_source_path(value: &str) -> Result<std::path::PathBuf, String> {
    let path = Path::new(value);
    if value.is_empty() {
        return Err("请选择外部 C 源文件。".into());
    }
    if normalize_path(value).as_deref() != Ok(value) {
        return Err("源码路径须为规范化的绝对路径。".into());
    }
    if !valid_c_extension(path) {
        return Err("外部源码须为 .c 文件。".into());
    }
    if !fs::symlink_metadata(path)
        .is_ok_and(|meta| meta.is_file() && !meta.file_type().is_symlink())
    {
        return Err("外部源码须为可读取的普通文件，不能为符号链接。".into());
    }
    fs::File::open(path).map_err(|_| "无法读取外部源码。".to_owned())?;
    Ok(path.to_owned())
}

fn valid_c_extension(path: &Path) -> bool {
    let Some(extension) = path.extension() else {
        return false;
    };
    if extension == "c" {
        return true;
    }
    if !extension.eq_ignore_ascii_case("c") {
        return false;
    }
    match (
        fs::canonicalize(path),
        fs::canonicalize(path.with_extension("c")),
    ) {
        (Ok(original), Ok(lowercase)) => original == lowercase,
        _ => false,
    }
}
