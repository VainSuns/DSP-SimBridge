use crate::{model::*, project_paths::normalize_path};
use std::{fs, path::Path};

pub(crate) fn validate_outputs(project: &Project, issues: &mut Vec<Issue>) {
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

pub(super) fn validate_source(
    source: &SourceConfig,
    catalog: &crate::sources::builtins::Catalog,
    selection: Selection,
    issues: &mut Vec<Issue>,
) {
    if source.mode == SourceMode::GeneratedExample {
        if let Err(message) = catalog.template(source.builtin.as_deref()) {
            super::error(issues, selection, "source_builtin", &message);
        }
    }
    let error = match source.mode {
        SourceMode::ExternalCopy => crate::sources::input_path(&source.path, false).err(),
        SourceMode::ExternalReference => Some("引用外部源码已停用，请重新选择源码来源。".into()),
        _ if !source.path.is_empty() => Some("当前来源无需指定外部源码。".into()),
        _ => None,
    };
    if let Some(message) = error {
        super::error(issues, selection, "source_path", &message);
    }
}
