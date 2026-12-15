//! Immutable candidate snapshots and guarded per-file output commits.
mod archive;
mod manifest;
mod reconcile;
use crate::model::{Id, Project};
use std::{
    fs,
    io::{Read, Seek, Write},
    path::PathBuf,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Category {
    Core,
    Generated,
    User,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    View,
    Create,
    Skip,
    Replace,
    Keep,
    Decide,
    Detach,
    Migrate,
    Archive,
    Remove,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::View => "—",
            Self::Create => "创建",
            Self::Skip => "跳过",
            Self::Replace => "替换",
            Self::Keep => "保留",
            Self::Decide => "待确认",
            Self::Detach => "解除管理",
            Self::Migrate => "迁移",
            Self::Archive => "归档",
            Self::Remove => "清理",
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum SourceOrigin {
    Board(crate::model::SourceMode),
    Algorithm(crate::model::SourceMode),
    Custom(Option<crate::model::InitFunction>),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub origin: Option<SourceOrigin>,
    pub path: PathBuf,
    pub category: Category,
    pub owner: String,
    pub algorithm_id: Option<Id>,
    pub bytes: Vec<u8>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Dependency {
    pub path: PathBuf,
    pub bytes: Vec<u8>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Build {
    pub candidates: Vec<Candidate>,
    pub dependencies: Vec<Dependency>,
}
#[derive(Clone, Debug)]
pub struct PreviewFile {
    pub candidate: Candidate,
    pub action: Action,
    pub choices: Vec<Action>,
    pub note: String,
}
#[derive(Clone, Debug)]
pub struct Preview {
    pub files: Vec<PreviewFile>,
    project: Project,
    build: Build,
    states: Vec<Option<Vec<u8>>>,
    content_only: bool,
    plan: Option<reconcile::Plan>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Created,
    Replaced,
    Skipped,
    Kept,
    Migrated,
    Archived,
    Removed,
    Failed,
    NotAttempted,
}
impl Outcome {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Created => "已创建",
            Self::Replaced => "已替换",
            Self::Skipped => "已跳过",
            Self::Kept => "已保留",
            Self::Migrated => "已迁移",
            Self::Archived => "已归档",
            Self::Removed => "已清理",
            Self::Failed => "失败",
            Self::NotAttempted => "未执行",
        }
    }
}
#[derive(Clone, Debug)]
pub struct FileResult {
    pub path: PathBuf,
    pub outcome: Outcome,
    pub message: String,
}
#[derive(Clone, Debug)]
pub struct CommitReport {
    pub success: bool,
    pub files: Vec<FileResult>,
    pub created_directories: Vec<PathBuf>,
    pub temporary_files_remaining: Vec<PathBuf>,
}

/// A candidate names the file the user reviewed, never a redirected alias.
pub(crate) fn validate_path(path: &std::path::Path) -> Result<(), String> {
    let requested = path.to_str().ok_or("文件路径编码无效。")?;
    let canonical = crate::project_paths::normalize_path(requested)
        .map_err(|error| format!("{}：{error}", path.display()))?;
    let same = if cfg!(windows) {
        requested
            .replace('/', "\\")
            .eq_ignore_ascii_case(&canonical.replace('/', "\\"))
    } else {
        requested == canonical
    };
    if !same {
        return Err(format!(
            "文件路径已重定向或不是规范路径：{}",
            path.display()
        ));
    }
    Ok(())
}

fn state(path: &std::path::Path) -> Result<Option<Vec<u8>>, String> {
    // Rechecking ancestors also catches a directory junction replaced after preview.
    validate_path(path)?;
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() => {
            return Err(format!("路径不是普通文件：{}", path.display()));
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("无法读取 {}：{error}", path.display())),
    }
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("无法读取 {}：{error}", path.display())),
    }
}
/// Shared by full validation and preview; performs no directory or file writes.
pub(crate) fn validate_targets(build: &Build) -> Result<(), String> {
    validate_layout(build)?;
    for file in &build.candidates {
        if !file.path.is_absolute() {
            return Err("输出路径必须为绝对路径。".into());
        }
        validate_path(&file.path)?;
        let mut parent = file.path.parent();
        while let Some(path) = parent {
            match fs::metadata(path) {
                Ok(metadata) if metadata.is_dir() => break,
                Ok(_) => return Err(format!("输出子目录被文件占用：{}", path.display())),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    parent = path.parent()
                }
                Err(error) => return Err(format!("无法读取输出目录 {}：{error}", path.display())),
            }
        }
        match fs::symlink_metadata(&file.path) {
            Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
                fs::File::open(&file.path)
                    .map_err(|error| format!("无法读取 {}：{error}", file.path.display()))?;
            }
            Ok(_) => {
                return Err(format!(
                    "输出文件位置被目录或链接占用：{}",
                    file.path.display()
                ));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("无法读取 {}：{error}", file.path.display())),
        }
        if build
            .dependencies
            .iter()
            .any(|source| path_key(&source.path) == path_key(&file.path))
        {
            return Err(format!("输出文件不能覆盖外部源码：{}", file.path.display()));
        }
    }
    Ok(())
}
/// Both content-only preview and the write pass must reject collisions, including
/// on case-insensitive filesystems, before any source can shadow a generated file.
pub(crate) fn validate_layout(build: &Build) -> Result<(), String> {
    let mut paths = std::collections::HashSet::new();
    for file in &build.candidates {
        if !paths.insert(path_key(&file.path)) {
            return Err(format!(
                "多个文件使用了同一输出路径：{}",
                file.path.display()
            ));
        }
    }
    // Even missing targets cannot simultaneously name a file and one of its subdirectories.
    for file in &build.candidates {
        if file
            .path
            .ancestors()
            .skip(1)
            .any(|parent| paths.contains(&path_key(parent)))
        {
            return Err(format!("候选文件与输出目录冲突：{}", file.path.display()));
        }
    }
    Ok(())
}
pub(crate) fn path_key(path: &std::path::Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.replace('/', "\\").to_lowercase()
    } else {
        text.to_lowercase()
    }
}

/// Rendered content has logical paths and never examines output directories.
pub fn content_preview(project: &Project, build: Build) -> Result<Preview, String> {
    let preview = Preview {
        files: build
            .candidates
            .iter()
            .cloned()
            .map(|candidate| PreviewFile {
                candidate,
                action: Action::View,
                choices: Vec::new(),
                note: String::new(),
            })
            .collect(),
        project: project.clone(),
        build,
        states: Vec::new(),
        content_only: true,
        plan: None,
    };
    preview.verify_dependencies()?;
    Ok(preview)
}

pub fn prepare(project: &Project, build: Build, cleanup: bool) -> Result<Preview, String> {
    reconcile::prepare(project, build, cleanup, None)
}
pub fn target_preview(project: &Project, build: Build, id: Id) -> Result<Preview, String> {
    reconcile::prepare(project, build, false, Some(id))
}
impl Preview {
    pub fn existing(&self, index: usize) -> Option<&[u8]> {
        self.states.get(index)?.as_deref()
    }
}
fn preview(project: &Project, build: Build) -> Result<Preview, String> {
    validate_targets(&build)?;
    let mut files = Vec::new();
    let mut states = Vec::new();
    for candidate in &build.candidates {
        let existing = state(&candidate.path)?;
        let action = match &existing {
            None => Action::Create,
            Some(bytes) if *bytes == candidate.bytes => Action::Skip,
            Some(_) if candidate.category == Category::User => Action::Keep,
            Some(_) => Action::Replace,
        };
        files.push(PreviewFile {
            candidate: candidate.clone(),
            action,
            choices: Vec::new(),
            note: String::new(),
        });
        states.push(existing);
    }
    let snapshot = Preview {
        files,
        project: project.clone(),
        build,
        states,
        content_only: false,
        plan: None,
    };
    snapshot.verify_targets()?;
    snapshot.verify_dependencies()?;
    Ok(snapshot)
}
impl Preview {
    pub fn cleanup(&self) -> bool {
        self.plan.as_ref().is_some_and(|p| p.cleanup)
    }
    pub fn adoption(&self) -> &[PathBuf] {
        self.plan.as_ref().map_or(&[], |p| &p.catalog.adoption)
    }
    pub fn unknown(&self) -> &[PathBuf] {
        self.plan.as_ref().map_or(&[], |p| &p.catalog.unknown)
    }
    pub fn approve_adoption(&mut self) -> &mut bool {
        &mut self.plan.as_mut().unwrap().approved
    }
    pub fn retired(&self) -> &[PathBuf] {
        self.plan.as_ref().map_or(&[], |p| &p.retired)
    }
    pub fn retain(&mut self, folder: PathBuf, retain: bool) {
        if let Some(plan) = &mut self.plan
            && plan.retired.contains(&folder)
        {
            if retain {
                plan.retained.insert(folder);
            } else {
                plan.retained.remove(&folder);
            }
        }
    }
    pub fn retained(&self, path: &std::path::Path) -> bool {
        self.plan.as_ref().is_some_and(|p| p.is_retained(path))
    }
    pub fn is_content_only(&self) -> bool {
        self.content_only
    }

    pub fn matches_project(&self, project: &Project) -> bool {
        let mut expected = self.project.clone();
        if self.content_only {
            expected.dsp_output.clone_from(&project.dsp_output);
            expected.sfun_output.clone_from(&project.sfun_output);
        }
        expected == *project
    }

    pub fn verify_content(&self, project: &Project, build: &Build) -> Result<(), String> {
        if !self.content_only
            || !self.matches_project(project)
            || self.build != *build
            || self.files.len() != build.candidates.len()
            || self
                .files
                .iter()
                .zip(&build.candidates)
                .any(|(file, candidate)| file.candidate != *candidate)
        {
            return Err("工程或生成内容已变化，请重新预览。".into());
        }
        self.verify_dependencies()
    }

    fn verify_targets(&self) -> Result<(), String> {
        for (file, expected) in self.files.iter().zip(&self.states) {
            let candidate = &file.candidate;
            if state(&candidate.path)? != *expected {
                return Err(format!(
                    "预览已失效，目标文件已变化：{}",
                    candidate.path.display()
                ));
            }
        }
        Ok(())
    }
    fn verify_dependencies(&self) -> Result<(), String> {
        for source in &self.build.dependencies {
            if state(&source.path)? != Some(source.bytes.clone()) {
                return Err(format!(
                    "预览已失效，外部源码已变化：{}",
                    source.path.display()
                ));
            }
        }
        Ok(())
    }
}
pub fn commit(
    snapshot: &Preview,
    current: &Project,
    build: &Build,
) -> Result<CommitReport, String> {
    if snapshot.content_only {
        return Err("请先选择输出目录并核对写入文件。".into());
    }
    if snapshot.project != *current
        || snapshot.build != *build
        || snapshot.files.len() != snapshot.states.len()
    {
        return Err("工程或生成内容已变化，请重新预览。".into());
    }
    let plan = snapshot.plan.as_ref().ok_or("请重新核对文件清单。")?;
    plan.verify(snapshot)?;
    snapshot.verify_dependencies()?;
    snapshot.verify_targets()?;
    let mut report = CommitReport {
        success: false,
        files: snapshot
            .files
            .iter()
            .map(|f| FileResult {
                path: f.candidate.path.clone(),
                outcome: Outcome::NotAttempted,
                message: String::new(),
            })
            .collect(),
        created_directories: Vec::new(),
        temporary_files_remaining: Vec::new(),
    };
    // Create directories first, then recheck the full snapshot before any file write.
    for (index, file) in snapshot.files.iter().enumerate() {
        if !matches!(
            file.action,
            Action::Create | Action::Replace | Action::Migrate
        ) {
            continue;
        }
        let parent = file.candidate.path.parent().ok_or("候选路径没有父目录。")?;
        let mut missing = Vec::new();
        let mut cursor = parent;
        while !cursor.is_dir() {
            missing.push(cursor.to_owned());
            let Some(next) = cursor.parent() else { break };
            cursor = next;
        }
        let created = fs::create_dir_all(parent);
        report
            .created_directories
            .extend(missing.into_iter().rev().filter(|path| path.is_dir()));
        if let Err(error) = created {
            report.files[index].outcome = Outcome::Failed;
            report.files[index].message = format!("创建目录失败：{error}");
            return Ok(report);
        }
    }
    if let Err(error) = snapshot
        .verify_dependencies()
        .and_then(|()| snapshot.verify_targets())
    {
        if let Some(first) = report.files.first_mut() {
            first.outcome = Outcome::Failed;
            first.message = error;
        }
        return Ok(report);
    }
    let batch = uuid::Uuid::new_v4().to_string();
    for index in 0..snapshot.files.len() {
        // Never retire the previous implementation before every new file is in place.
        if index == plan.active {
            plan.catalog.verify()?;
            snapshot.verify_dependencies()?;
            for (file, expected) in snapshot
                .files
                .iter()
                .zip(&snapshot.states)
                .take(plan.active)
            {
                let wanted = if file.action == Action::Keep {
                    expected.as_deref()
                } else {
                    Some(file.candidate.bytes.as_slice())
                };
                if state(&file.candidate.path)?.as_deref() != wanted {
                    return Err(format!(
                        "目标文件已变化，取消清理：{}",
                        file.candidate.path.display()
                    ));
                }
            }
        }
        let result = archive::apply(snapshot, index, &batch, &mut report.files[index].message);
        match result {
            Ok(outcome) => report.files[index].outcome = outcome,
            Err(error) => {
                report.files[index].outcome = Outcome::Failed;
                report.files[index].message = error.message;
                if let Some(path) = error.temporary_path {
                    report.temporary_files_remaining.push(path);
                }
                return Ok(report);
            }
        }
    }
    if let Err(error) = plan.finish(snapshot) {
        report.files.push(FileResult {
            path: current.dsp_output.clone().into(),
            outcome: Outcome::Failed,
            message: error,
        });
        return Ok(report);
    }
    report.success = true;
    Ok(report)
}
struct WriteFailure {
    message: String,
    temporary_path: Option<PathBuf>,
}
impl From<String> for WriteFailure {
    fn from(message: String) -> Self {
        Self {
            message,
            temporary_path: None,
        }
    }
}
fn cleanup_temporary(temp: tempfile::NamedTempFile, message: String) -> WriteFailure {
    let path = temp.path().to_owned();
    match temp.close() {
        Ok(()) => message.into(),
        Err(error) => WriteFailure {
            message: format!("{message}；临时文件清理失败：{}（{error}）", path.display()),
            temporary_path: Some(path),
        },
    }
}
fn write_file(
    candidate: &Candidate,
    action: Action,
    expected: &Option<Vec<u8>>,
) -> Result<(), WriteFailure> {
    let parent = candidate
        .path
        .parent()
        .ok_or_else(|| WriteFailure::from("候选路径没有父目录。".to_owned()))?;
    let mut temp = tempfile::Builder::new()
        .prefix(".simbridge-")
        .tempfile_in(parent)
        .map_err(|error| WriteFailure::from(format!("创建临时文件失败：{error}")))?;
    let prepared = (|| -> Result<(), String> {
        temp.write_all(&candidate.bytes)
            .and_then(|()| temp.as_file().sync_all())
            .map_err(|error| format!("写入临时文件失败：{error}"))?;
        temp.as_file_mut()
            .rewind()
            .map_err(|error| format!("校验临时文件失败：{error}"))?;
        let mut actual = Vec::new();
        temp.as_file_mut()
            .read_to_end(&mut actual)
            .map_err(|error| format!("校验临时文件失败：{error}"))?;
        if actual != candidate.bytes {
            return Err("临时文件内容校验失败，未替换目标。".into());
        }
        if state(&candidate.path)? != *expected {
            return Err("文件在提交前发生变化，未覆盖。".into());
        }
        Ok(())
    })();
    if let Err(message) = prepared {
        return Err(cleanup_temporary(temp, message));
    }
    let published = if action == Action::Create {
        temp.persist_noclobber(&candidate.path)
    } else {
        temp.persist(&candidate.path)
    };
    if let Err(error) = published {
        return Err(cleanup_temporary(error.file, error.error.to_string()));
    }
    if state(&candidate.path)? != Some(candidate.bytes.clone()) {
        return Err("写入后文件校验失败。".to_owned().into());
    }
    Ok(())
}
