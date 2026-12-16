//! Deterministic project generation, using the existing C runtime and protocol templates.
mod c6655;
mod c6655_ccs;
mod dsp;
mod dsp_instance;
mod dsp_project;
mod dsp_wire;
mod f28377d;
mod host;
#[cfg(test)]
mod host_semantics_tests;
mod host_sfun;
mod host_wire;
#[cfg(test)]
mod output_tests;
#[cfg(test)]
mod pc_semantics_tests;
mod source;
#[cfg(test)]
mod source_tests;
#[cfg(test)]
mod tests;

use crate::{
    devices, interface,
    model::*,
    output::{self, Build, Candidate, Category, CommitReport, Dependency, Preview},
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

pub fn build(project: &Project) -> Result<Build, String> {
    let resolution = devices::resolve(project);
    let resolved = resolution.resolved.ok_or_else(|| {
        resolution
            .issues
            .iter()
            .filter(|issue| issue.severity == Severity::Error)
            .map(|issue| issue.message.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    build_resolved(project, &resolved)
}

fn build_resolved(project: &Project, resolved: &devices::ResolvedProject) -> Result<Build, String> {
    let build = render_resolved(project, resolved)?;
    output::validate_targets(&build)?;
    Ok(build)
}

fn render_resolved(
    project: &Project,
    resolved: &devices::ResolvedProject,
) -> Result<Build, String> {
    let dsp_root = PathBuf::from(&project.dsp_output);
    let sfun_root = PathBuf::from(&project.sfun_output);
    let mut result = Build {
        candidates: Vec::new(),
        dependencies: Vec::new(),
    };
    for target in &resolved.targets {
        if target.kind == TargetKind::C6655
            && resolved.instances.iter().any(|i| i.target_id == target.id)
        {
            c6655_ccs::generate(
                project,
                project.target(target.id).ok_or("目标板不存在")?,
                &dsp_root.join(format!("target_{}", target.id)),
                &mut result,
            )?;
        }
        dsp::target(
            project,
            target,
            &resolved,
            &dsp_root.join(format!("target_{}", target.id)),
            &mut result,
        )?;
    }
    for instance in &resolved.instances {
        let algorithm = project
            .algorithm(instance.algorithm_id)
            .ok_or("算法不存在。")?;
        let names = Names::new(&algorithm.generated_name)?;
        host::instance(
            algorithm,
            instance,
            &sfun_root.join(&names.name),
            &mut result,
        )?;
    }
    for file in &result.candidates {
        if !(descendant(&dsp_root, &file.path) || descendant(&sfun_root, &file.path)) {
            return Err("输出文件路径越过工程输出目录。".into());
        }
    }
    Ok(result)
}

fn content_build(project: &Project) -> Result<Build, String> {
    let resolution = devices::resolve_content(project);
    let resolved = resolution.resolved.ok_or_else(|| {
        resolution
            .issues
            .iter()
            .filter(|issue| issue.severity == Severity::Error)
            .map(|issue| issue.message.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let build = render_content(project, &resolved)?;
    output::validate_layout(&build)?;
    Ok(build)
}

fn render_content(project: &Project, resolved: &devices::ResolvedProject) -> Result<Build, String> {
    let mut logical = project.clone();
    logical.dsp_output = "DSP".into();
    logical.sfun_output = "S-Function".into();
    render_resolved(&logical, resolved)
}

pub fn validate(project: &Project) -> Vec<Issue> {
    let mut resolution = devices::resolve_content(project);
    if let Some(resolved) = &resolution.resolved {
        let failure = match render_content(project, resolved) {
            Ok(build) => output::validate_layout(&build)
                .err()
                .map(|message| (Selection::CustomFiles, "custom_files", message)),
            Err(message) => Some((Selection::Sources, "source_path", message)),
        };
        if let Some((selection, field, message)) = failure {
            resolution.issues.push(Issue {
                severity: Severity::Error,
                selection,
                field,
                message,
            });
        }
    }
    resolution.issues
}

pub fn content_preview(project: &Project) -> Result<Preview, String> {
    output::content_preview(project, content_build(project)?)
}

pub fn prepare_write(preview: &Preview, project: &Project) -> Result<Preview, String> {
    preview.verify_content(project, &content_build(project)?)?;
    self::preview(project)
}

pub fn preview(project: &Project) -> Result<Preview, String> {
    output::prepare(project, build(project)?, false)
}
fn cleanup_build(project: &Project) -> Result<Build, String> {
    if !project.algorithms.is_empty() {
        return build(project);
    }
    let mut issues = Vec::new();
    devices::validate_outputs(project, &mut issues);
    if let Some(issue) = issues.into_iter().find(|i| i.severity == Severity::Error) {
        return Err(issue.message);
    }
    Ok(Build {
        candidates: Vec::new(),
        dependencies: Vec::new(),
    })
}
pub fn cleanup_preview(project: &Project) -> Result<Preview, String> {
    output::prepare(project, cleanup_build(project)?, true)
}
pub fn commit(preview: &Preview, project: &Project) -> Result<CommitReport, String> {
    let build = if preview.cleanup() {
        cleanup_build(project)?
    } else {
        build(project)?
    };
    output::commit(preview, project, &build)
}
fn descendant(root: &Path, path: &Path) -> bool {
    let root = root
        .to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_owned();
    let path = path.to_string_lossy().replace('\\', "/");
    let (root, path) = if cfg!(windows) {
        (root.to_lowercase(), path.to_lowercase())
    } else {
        (root, path)
    };
    path == root || path.starts_with(&(root + "/"))
}
pub(super) struct Names {
    name: String,
    upper: String,
    typed: String,
}
impl Names {
    fn new(name: &str) -> Result<Self, String> {
        interface::validate_name(name)?;
        let typed = devices::typed_prefix(name);
        Ok(Self {
            name: name.into(),
            upper: name.to_ascii_uppercase(),
            typed,
        })
    }
    fn render(&self, template: &str) -> String {
        template
            .replace("@NAME@", &self.name)
            .replace("@MACRO@", &self.upper)
            .replace("@TYPED@", &self.typed)
    }
}
pub(super) fn render(template: &str, values: &[(&str, String)]) -> String {
    values
        .iter()
        .fold(normalized(template), |text, (key, value)| {
            text.replace(&format!("@{key}@"), value)
        })
}
pub(super) fn add(
    result: &mut Build,
    root: &Path,
    relative: &str,
    category: Category,
    owner: &str,
    id: Option<Id>,
    text: String,
) {
    result.candidates.push(Candidate {
        origin: None,
        path: root.join(relative),
        category,
        owner: owner.into(),
        algorithm_id: id,
        bytes: normalized(&text).into_bytes(),
    });
}
fn normalized(text: &str) -> String {
    format!(
        "{}\n",
        text.trim_start_matches('\u{feff}')
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .trim_end_matches('\n')
    )
}
pub(super) fn c_type(kind: VariableType, dsp: bool, c6655: bool) -> &'static str {
    match kind {
        VariableType::Int16 => "int16_t",
        VariableType::Uint16 => "uint16_t",
        VariableType::Int32 => "int32_t",
        VariableType::Uint32 => "uint32_t",
        VariableType::Single => "float",
        VariableType::Double if dsp && !c6655 => "long double",
        VariableType::Double => "double",
    }
}

fn target_build(project: &Project, id: Id, host_files: bool) -> Result<Build, String> {
    let mut local = project.clone();
    local.targets.retain(|t| t.id == id);
    local.io_devices.retain(|d| d.target_id == Some(id));
    local.algorithms.retain(|a| {
        project
            .device_for(a)
            .is_some_and(|d| d.target_id == Some(id))
    });
    if local.algorithms.is_empty() {
        return Err("目标没有已绑定算法".into());
    }
    let mut issues = Vec::new();
    devices::validate_outputs(&local, &mut issues);
    if let Some(issue) = issues.iter().find(|i| {
        i.severity == Severity::Error && !(i.field == "sfun_output" && local.sfun_output.is_empty())
    }) {
        return Err(issue.message.clone());
    }
    let resolution = devices::resolve_content(&local);
    let resolved = resolution.resolved.ok_or_else(|| {
        resolution
            .issues
            .iter()
            .map(|i| i.message.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let target = resolved.targets.first().ok_or("找不到目标")?;
    let root = Path::new(&project.dsp_output).join(format!("target_{id}"));
    let mut result = Build {
        candidates: vec![],
        dependencies: vec![],
    };
    if target.kind == TargetKind::C6655 {
        c6655_ccs::generate(&local, &local.targets[0], &root, &mut result)?;
    }
    dsp::target(&local, target, &resolved, &root, &mut result)?;
    if result
        .candidates
        .iter()
        .any(|c| !descendant(&root, &c.path))
    {
        return Err("目标文件超出工程目录".into());
    }
    if host_files && !project.sfun_output.is_empty() {
        for instance in &resolved.instances {
            let algorithm = local.algorithm(instance.algorithm_id).ok_or("算法不存在")?;
            let names = Names::new(&algorithm.generated_name)?;
            host::instance(
                algorithm,
                instance,
                &Path::new(&local.sfun_output).join(names.name),
                &mut result,
            )?;
        }
    }
    output::validate_targets(&result)?;
    Ok(result)
}
pub fn combined_preview(project: &Project, id: Id) -> Result<Preview, String> {
    output::target_preview(project, target_build(project, id, true)?, id)
}
pub fn combined_commit(
    project: &Project,
    id: Id,
    preview: &Preview,
) -> Result<CommitReport, String> {
    output::commit(preview, project, &target_build(project, id, true)?)
}
#[cfg(test)]
pub fn target_preview(project: &Project, id: Id) -> Result<Preview, String> {
    output::target_preview(project, target_build(project, id, false)?, id)
}
#[cfg(test)]
pub fn target_commit(project: &Project, id: Id, preview: &Preview) -> Result<CommitReport, String> {
    output::commit(preview, project, &target_build(project, id, false)?)
}
