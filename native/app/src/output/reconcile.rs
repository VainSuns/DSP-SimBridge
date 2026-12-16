//! Compare the last generation, the current files and the requested output.
use super::{
    manifest::{Catalog, Entry, digest, split, target_id},
    *,
};
use crate::model::SourceMode;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Debug)]
pub(super) struct Plan {
    pub catalog: Catalog,
    pub cleanup: bool,
    pub active: usize,
    pub backups: BTreeSet<usize>,
    pub retained: BTreeSet<PathBuf>,
    pub retired: Vec<PathBuf>,
    pub approved: bool,
    pub decisions: Vec<(Candidate, Vec<Action>)>,
}
impl Plan {
    pub fn verify(&self, preview: &Preview) -> Result<(), String> {
        if !self.catalog.adoption.is_empty() && !self.approved {
            return Err("请确认接管已有输出目录。".into());
        }
        if self.decisions.len() != preview.files.len() {
            return Err("待处理文件已变化。".into());
        }
        for (i, ((candidate, choices), file)) in
            self.decisions.iter().zip(&preview.files).enumerate()
        {
            if candidate != &file.candidate {
                return Err("预览已变化，请重新预览。".into());
            }
            if self.is_retained(&candidate.path) {
                continue;
            }
            if !choices.contains(&file.action) || file.action == Action::Decide {
                return Err(format!("请先选择处理方式：{}", candidate.path.display()));
            }
            if i < self.active && file.action == Action::Keep {
                if let Some(SourceOrigin::Custom(Some(init))) = &candidate.origin {
                    init.verify(
                        &candidate.path,
                        preview.states[i].as_deref().unwrap_or_default(),
                    )
                    .map_err(|e| format!("无法保留本地副本：{e} 可选择归档并替换。"))?;
                }
            }
        }
        self.catalog.verify()
    }
    pub fn is_retained(&self, path: &Path) -> bool {
        self.retained.iter().any(|dir| path.starts_with(dir))
    }
    pub fn finish(&self, snapshot: &Preview) -> Result<(), String> {
        let mut next = BTreeMap::new();
        if self.cleanup {
            for (path, entry) in &self.catalog.old {
                if !snapshot.files.iter().any(|f| f.candidate.path == *path) {
                    next.insert(path.clone(), entry.clone());
                }
            }
        }
        for (i, file) in snapshot.files.iter().enumerate() {
            let c = &file.candidate;
            let retained = self.is_retained(&c.path) || file.action == Action::Keep;
            if file.action == Action::Detach && !retained {
                continue;
            }
            let expected = if retained {
                snapshot.states[i].as_deref()
            } else if i < self.active {
                Some(c.bytes.as_slice())
            } else {
                None
            };
            if state(&c.path)?.as_deref() != expected {
                return Err(format!(
                    "提交期间文件变化，未更新清单：{}",
                    c.path.display()
                ));
            }
            if retained {
                if i < self.active && (c.category == Category::User || c.owner == "CCS") {
                    // An accepted user file belongs to the current instance. Its edited
                    // contents must not become the template baseline.
                    let record = Entry::new(&snapshot.project, &snapshot.build.candidates[i]);
                    next.insert(c.path.clone(), record);
                } else if let Some(old) = self.catalog.old.get(&c.path) {
                    let mut record = old.clone();
                    record.retired = i >= self.active;
                    next.insert(c.path.clone(), record);
                }
            } else if i < self.active {
                next.insert(
                    c.path.clone(),
                    Entry::new(&snapshot.project, &snapshot.build.candidates[i]),
                );
            }
        }
        self.catalog.save(&snapshot.project, &next)
    }
}

fn external_source(project: &Project, build: &Build, path: &Path) -> bool {
    let matches = |s: &str| !s.is_empty() && path_key(path) == path_key(Path::new(s));
    build
        .dependencies
        .iter()
        .any(|d| path_key(path) == path_key(&d.path))
        || project.algorithms.iter().any(|a| matches(&a.source.path))
        || project.targets.iter().any(|t| {
            matches(&t.board_source.path)
                || t.ccs.custom_cmd.as_deref().is_some_and(matches)
                || t.custom_files.iter().any(|f| matches(&f.source_path))
        })
}

pub(super) fn prepare(
    project: &Project,
    build: Build,
    cleanup: bool,
    scope: Option<Id>,
) -> Result<Preview, String> {
    let catalog = Catalog::load(project, &build, scope)?;
    let mut snapshot = preview(project, build)?;
    if cleanup {
        snapshot.files.clear();
        snapshot.states.clear();
    }
    let active = snapshot.files.len();
    let dsp = Path::new(&project.dsp_output);
    let current: BTreeSet<_> = snapshot
        .build
        .candidates
        .iter()
        .map(|f| path_key(&f.path))
        .collect();
    let mut retired = Vec::new();
    for folder in &catalog.groups {
        if let Some((name, _)) = split(dsp, folder)
            && let Some(id) = target_id(name)
            && project.target(id).is_none()
        {
            retired.push(folder.clone());
        }
    }
    let backups = plan_changes(project, &catalog, &mut snapshot, &current)?;
    plan_stale(project, &catalog, &mut snapshot, &current, cleanup)?;
    if cleanup && snapshot.files.is_empty() {
        return Err("没有可清理的已登记文件。".into());
    }
    let decisions = snapshot
        .files
        .iter()
        .map(|f| {
            (
                f.candidate.clone(),
                if f.choices.is_empty() {
                    vec![f.action]
                } else {
                    f.choices.clone()
                },
            )
        })
        .collect();
    snapshot.plan = Some(Plan {
        catalog,
        cleanup,
        active,
        backups,
        retained: retired.iter().cloned().collect(),
        retired,
        approved: false,
        decisions,
    });
    snapshot.verify_targets()?;
    Ok(snapshot)
}

fn plan_changes(
    project: &Project,
    catalog: &Catalog,
    snapshot: &mut Preview,
    current: &BTreeSet<String>,
) -> Result<BTreeSet<usize>, String> {
    let dsp = Path::new(&project.dsp_output);
    let mut backups = BTreeSet::new();
    for (i, file) in snapshot.files.iter_mut().enumerate() {
        let c = &mut file.candidate;
        let old = catalog.old.get(&c.path);
        let on_disk = &snapshot.states[i];
        let entry = Entry::new(project, c);
        let mut note = String::new();
        let mut choices = vec![];
        let mut action = file.action;
        let mut migration = false;
        if c.category == Category::User
            && c.algorithm_id.is_some()
            && let Some((_, relative)) = split(dsp, &c.path)
        {
            let mut sources = catalog.old.iter().filter(|(path, record)| {
                !record.retired
                    && record.category == Category::User
                    && record.algorithm_id == c.algorithm_id
                    && record.owner == c.owner
                    && record.source_mode == entry.source_mode
                    && split(dsp, path).is_some_and(|(_, rel)| rel == relative)
                    && !current.contains(&path_key(path))
                    && !external_source(project, &snapshot.build, path)
            });
            if let Some((from, _)) = sources.next() {
                if sources.next().is_some() {
                    return Err(format!(
                        "有多份历史实现，请先处理旧输出：{}",
                        c.path.display()
                    ));
                }
                if let Some(bytes) = state(from)? {
                    note = format!("迁移自 {}", from.display());
                    c.bytes = bytes;
                    migration = true;
                    action = Action::Decide;
                    choices.push(Action::Migrate);
                    if on_disk.is_some() {
                        choices.push(Action::Keep);
                        backups.insert(i);
                    }
                }
            }
        }
        if !migration
            && let Some(bytes) = on_disk
            && *bytes != c.bytes
        {
            let same_owner = old.is_some_and(|e| {
                e.algorithm_id == entry.algorithm_id
                    && e.category == entry.category
                    && e.custom == entry.custom
            });
            let changed_owner = old.is_some() && !same_owner;
            let xml = if c.owner == "CCS" {
                crate::ccs::xml_digest(bytes)
            } else {
                None
            };
            let local_change =
                old.is_none_or(|e| e.sha256 != digest(bytes) && (xml.is_none() || xml != e.xml));
            if c.owner == "CCS"
                && same_owner
                && (xml.is_some() && xml == entry.xml
                    || old.is_some_and(|e| e.sha256 == entry.sha256))
            {
                file.action = Action::Keep;
                file.note = "保留 CCS 本地设置".into();
                continue;
            }
            let external = matches!(
                c.origin,
                Some(
                    SourceOrigin::Algorithm(SourceMode::ExternalCopy)
                        | SourceOrigin::Board(SourceMode::ExternalCopy)
                        | SourceOrigin::Custom(_)
                )
            );
            let tracking_copy = external
                && same_owner
                && old.is_some_and(|e| e.source_mode == Some(SourceMode::ExternalCopy));
            if tracking_copy && !local_change {
                action = Action::Replace;
                note = "外部文件已更新".into();
            } else if c.category == Category::User || changed_owner || local_change {
                backups.insert(i);
                choices = vec![Action::Keep, Action::Replace];
                let changed_mode = c.origin.is_some()
                    && old.is_some_and(|e| {
                        e.source_mode.is_some() && e.source_mode != entry.source_mode
                    });
                let both_changed = tracking_copy && old.is_some_and(|e| e.sha256 != entry.sha256);
                if changed_owner || changed_mode || both_changed || c.category != Category::User {
                    note = if changed_owner {
                        "文件归属已变化"
                    } else if changed_mode {
                        "源码方式已更改，请选择是否替换已有实现"
                    } else if both_changed {
                        "外部文件和本地副本均已修改"
                    } else {
                        "已有文件与生成记录不符"
                    }
                    .into();
                    action = Action::Decide;
                } else {
                    action = Action::Keep;
                    if old.is_some_and(|e| {
                        e.source_mode != entry.source_mode || e.sha256 != entry.sha256
                    }) {
                        note = "模板或外部源码已变化".into();
                    }
                }
            }
        }
        file.action = action;
        file.choices = choices;
        file.note = note;
    }
    Ok(backups)
}

fn plan_stale(
    project: &Project,
    catalog: &Catalog,
    snapshot: &mut Preview,
    current: &BTreeSet<String>,
    cleanup: bool,
) -> Result<(), String> {
    let dsp = Path::new(&project.dsp_output);
    let mut stale = Vec::new();
    for (path, entry) in &catalog.old {
        if current.contains(&path_key(path)) || external_source(project, &snapshot.build, path) {
            continue;
        }
        if cleanup
            && !entry.retired
            && entry.category == Category::User
            && entry.algorithm_id.is_some_and(|id| {
                project.algorithm(id).is_some_and(|a| {
                    a.generated_name == entry.owner && Some(a.source.mode) == entry.source_mode
                })
            })
        {
            continue; // A pending migration must run through normal generation first.
        }
        let Some(bytes) = state(path)? else { continue };
        let user = entry.category == Category::User;
        let board = user
            && !entry.custom
            && entry.algorithm_id.is_none()
            && split(dsp, path)
                .and_then(|(name, _)| target_id(name))
                .is_some_and(|id| project.target(id).is_some());
        let renamed = entry
            .algorithm_id
            .and_then(|id| project.algorithm(id))
            .is_some_and(|a| a.generated_name != entry.owner);
        let manual = user
            && !entry.custom
            && split(dsp, path).is_some_and(|(name, rel)| {
                if let Some(id) = entry.algorithm_id {
                    project
                        .algorithm(id)
                        .is_some_and(|a| a.source.mode == SourceMode::Manual)
                        && rel
                            .file_name()
                            .is_some_and(|f| f.to_string_lossy().ends_with("_algorithm.c"))
                } else {
                    target_id(name)
                        .and_then(|id| project.target(id))
                        .is_some_and(|t| t.board_source.mode == SourceMode::Manual)
                }
            });
        let (action, choices, note) = if entry.owner == "CCS" && !cleanup {
            (Action::Keep, vec![], "保留未启用的工程配置")
        } else if manual {
            (
                Action::Detach,
                vec![Action::Detach, Action::Archive],
                "保留原文件，后续由用户管理",
            )
        } else if board {
            (Action::Keep, vec![], "保留板级实现")
        } else if user || digest(&bytes) != entry.sha256 {
            (
                Action::Decide,
                vec![Action::Archive, Action::Keep],
                if user && renamed {
                    "生成名称已更改，请手动迁移实现"
                } else if user {
                    "已停用的用户文件"
                } else {
                    "已修改的过期文件"
                },
            )
        } else {
            (Action::Remove, vec![], "已停用的生成文件")
        };
        let file = PreviewFile {
            candidate: Candidate {
                origin: None,
                path: path.clone(),
                category: entry.category,
                owner: entry.owner.clone(),
                algorithm_id: entry.algorithm_id,
                bytes: bytes.clone(),
            },
            action,
            choices,
            note: note.into(),
        };
        stale.push((file, Some(bytes)));
    }
    // Archive user files before removing reproducible obsolete files.
    stale.sort_by_key(|(file, _)| file.action == Action::Remove);
    for (file, bytes) in stale {
        snapshot.files.push(file);
        snapshot.states.push(bytes);
    }
    Ok(())
}
