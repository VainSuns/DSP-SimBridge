//! Ownership of generated output. Only indexed, canonical relative names are eligible for cleanup.
use super::*;
use crate::model::{SourceMode, TargetKind};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const INDEX: &str = ".pil-output.json";
const LIST: &str = ".pil-manifest.json";

pub(super) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub category: Category,
    pub retired: bool,
    pub algorithm_id: Option<Id>,
    pub source_mode: Option<SourceMode>,
    #[serde(default)]
    pub custom: bool,
    pub owner: String,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xml: Option<String>,
}
impl Entry {
    pub fn new(project: &Project, c: &Candidate) -> Self {
        Self {
            retired: false,
            category: c.category,
            algorithm_id: c.algorithm_id,
            owner: c.owner.clone(),
            source_mode: match c.origin {
                Some(SourceOrigin::Board(mode) | SourceOrigin::Algorithm(mode)) => Some(mode),
                Some(SourceOrigin::Custom(_)) => Some(SourceMode::ExternalCopy),
                None => c
                    .algorithm_id
                    .and_then(|id| project.algorithm(id))
                    .map(|a| a.source.mode),
            },
            custom: matches!(c.origin, Some(SourceOrigin::Custom(_))),
            sha256: digest(&c.bytes),
            xml: if c.owner == "CCS" {
                crate::ccs::xml_digest(&c.bytes)
            } else {
                None
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    version: u32,
    project_id: String,
    output: String,
    directories: BTreeSet<String>,
    counters: crate::model::IdCounters,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    project_id: String,
    directory: String,
    target_kind: Option<TargetKind>,
    files: BTreeMap<String, Entry>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Catalog {
    scope: Option<Id>,
    host_names: BTreeSet<String>,
    pub old: BTreeMap<PathBuf, Entry>,
    pub documents: BTreeMap<PathBuf, Option<Vec<u8>>>,
    pub groups: BTreeSet<PathBuf>,
    pub adoption: Vec<PathBuf>,
    pub unknown: Vec<PathBuf>,
}

fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('.')
        && !s.ends_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}
pub(super) fn target_id(s: &str) -> Option<Id> {
    let id = s.strip_prefix("target_")?.parse::<Id>().ok()?;
    (id != 0 && s == format!("target_{id}")).then_some(id)
}
fn parse<T: serde::de::DeserializeOwned>(raw: &[u8], path: &Path) -> Result<T, String> {
    serde_json::from_slice(raw).map_err(|_| format!("清单损坏，已停止写入：{}", path.display()))
}
pub(super) fn roots(project: &Project) -> [(&Path, &'static str); 2] {
    [
        (Path::new(&project.dsp_output), "DSP"),
        (Path::new(&project.sfun_output), "S-Function"),
    ]
}
pub(super) fn split<'a>(root: &Path, path: &'a Path) -> Option<(&'a str, &'a Path)> {
    let mut parts = path.strip_prefix(root).ok()?.components();
    Some((parts.next()?.as_os_str().to_str()?, parts.as_path()))
}

impl Catalog {
    pub fn load(project: &Project, build: &Build, scope: Option<Id>) -> Result<Self, String> {
        uuid::Uuid::parse_str(&project.project_id).map_err(|_| "工程标识无效。")?;
        let mut catalog = Self {
            scope,
            ..Self::default()
        };
        if scope.is_some() && !project.sfun_output.is_empty() {
            catalog.host_names = build
                .candidates
                .iter()
                .filter_map(|file| {
                    split(Path::new(&project.sfun_output), &file.path)
                        .map(|(name, _)| name.to_string())
                })
                .collect();
        }
        let mut known = BTreeSet::new();
        for (root, output) in roots(project) {
            let dsp = output == "DSP";
            if scope.is_some() && !dsp && catalog.host_names.is_empty() {
                continue;
            }
            let index_path = root.join(INDEX);
            let original = state(&index_path)?;
            let indexed = if let Some(bytes) = &original {
                let index: Index = parse(bytes, &index_path)?;
                if index.version != 1
                    || index.output != output
                    || index.project_id != project.project_id
                {
                    return Err(format!(
                        "输出目录属于其他工程或版本，请更换目录：{}",
                        root.display()
                    ));
                }
                let last = index.counters;
                let current = project.counters;
                if last.target > current.target
                    || last.algorithm > current.algorithm
                    || last.io_device > current.io_device
                    || last.peripheral > current.peripheral
                {
                    return Err(format!(
                        "工程早于已有输出，请打开最新工程或更换输出目录：{}",
                        root.display()
                    ));
                }
                index.directories
            } else {
                if root.is_dir()
                    && fs::read_dir(root)
                        .map_err(|e| e.to_string())?
                        .next()
                        .is_some()
                {
                    catalog.adoption.push(root.to_owned());
                }
                BTreeSet::new()
            };
            let first = original.is_none();
            catalog.documents.insert(index_path, original);
            let mut names = indexed.clone();
            for file in &build.candidates {
                if let Some((name, _)) = split(root, &file.path) {
                    names.insert(name.to_owned());
                }
            }
            for name in names {
                let id = target_id(&name);
                if !valid_name(&name)
                    || (dsp && id.is_none())
                    || !known.insert(path_key(&root.join(&name)))
                {
                    return Err(format!("输出清单目录无效或重复：{name}"));
                }
                if scope.is_some()
                    && if dsp {
                        scope != id
                    } else {
                        !catalog.host_names.contains(&name)
                    }
                {
                    continue;
                }
                let folder = root.join(&name);
                let path = folder.join(LIST);
                let raw = state(&path)?;
                if let Some(bytes) = &raw {
                    let list: Manifest = parse(bytes, &path)?;
                    if list.version != 1
                        || list.project_id != project.project_id
                        || list.directory != name
                        || dsp != list.target_kind.is_some()
                        || (dsp
                            && id
                                .and_then(|i| project.target(i))
                                .is_some_and(|t| Some(t.kind) != list.target_kind))
                    {
                        return Err(format!("文件归属冲突：{}", path.display()));
                    }
                    if !indexed.contains(&name) && !list.files.is_empty() {
                        catalog.adoption.push(folder.clone());
                    }
                    for (relative, entry) in list.files {
                        let full = folder.join(&relative);
                        if !(relative.split('/').all(crate::sources::valid_component)
                            || (dsp
                                && entry.owner == "CCS"
                                && matches!(
                                    relative.as_str(),
                                    ".project" | ".cproject" | ".ccsproject"
                                )))
                            || entry.sha256.len() != 64
                            || !entry.sha256.bytes().all(|b| b.is_ascii_hexdigit())
                            || !known.insert(path_key(&full))
                        {
                            return Err(format!("文件清单无效：{}", path.display()));
                        }
                        validate_path(&full)?;
                        // Without the parent index a child cannot authorise stale-file removal.
                        if !first && indexed.contains(&name) {
                            catalog.old.insert(full, entry);
                        }
                    }
                } else if indexed.contains(&name) && folder.exists() {
                    catalog.adoption.push(folder.clone());
                }
                catalog.documents.insert(path, raw);
                catalog.groups.insert(folder);
            }
        }
        let managed: BTreeSet<_> = build
            .candidates
            .iter()
            .map(|c| path_key(&c.path))
            .chain(catalog.old.keys().map(|p| path_key(p)))
            .collect();
        for folder in &catalog.groups {
            if folder.is_dir() {
                scan(folder, &managed, &mut catalog.unknown)?;
            }
        }
        catalog.unknown.sort();
        Ok(catalog)
    }

    pub fn verify(&self) -> Result<(), String> {
        for (path, expected) in &self.documents {
            if state(path)? != *expected {
                return Err(format!("文件清单已变化，请重新预览：{}", path.display()));
            }
        }
        Ok(())
    }

    pub fn save(
        &self,
        project: &Project,
        entries: &BTreeMap<PathBuf, Entry>,
    ) -> Result<(), String> {
        self.verify()?;
        for (root, output) in roots(project) {
            if self.scope.is_some() && output != "DSP" && self.host_names.is_empty() {
                continue;
            }
            let mut index = Index {
                version: 1,
                counters: project.counters,
                project_id: project.project_id.clone(),
                output: output.into(),
                directories: BTreeSet::new(),
            };
            if let Some(id) = self.scope
                && let Some(raw) = &self.documents[&root.join(INDEX)]
            {
                let previous: Index = parse(raw, &root.join(INDEX))?;
                index
                    .directories
                    .extend(previous.directories.into_iter().filter(|s| {
                        if output == "DSP" {
                            target_id(s) != Some(id)
                        } else {
                            !self.host_names.contains(s)
                        }
                    }));
            }
            for folder in self.groups.iter().filter(|g| g.parent() == Some(root)) {
                let name = folder.file_name().unwrap().to_str().unwrap().to_owned();
                let path = folder.join(LIST);
                let files: BTreeMap<_, _> = entries
                    .iter()
                    .filter_map(|(p, e)| {
                        let relative = p.strip_prefix(folder).ok()?;
                        Some((relative.to_string_lossy().replace('\\', "/"), e.clone()))
                    })
                    .collect();
                if files.is_empty() {
                    if let Some(previous) = &self.documents[&path] {
                        super::archive::remove_checked(&path, previous)?;
                        let _ = fs::remove_dir(folder);
                    }
                    continue;
                }
                let target_kind = if output == "DSP" {
                    target_id(&name)
                        .and_then(|id| project.target(id))
                        .map(|t| t.kind)
                        .or_else(|| {
                            self.documents[&path].as_ref().and_then(|b| {
                                serde_json::from_slice::<Manifest>(b).ok()?.target_kind
                            })
                        })
                } else {
                    None
                };
                let list = Manifest {
                    version: 1,
                    project_id: project.project_id.clone(),
                    directory: name.clone(),
                    target_kind,
                    files,
                };
                self.publish(path, &list)?;
                index.directories.insert(name);
            }
            if !index.directories.is_empty() || self.documents[&root.join(INDEX)].is_some() {
                self.publish(root.join(INDEX), &index)?;
            }
        }
        Ok(())
    }

    fn publish(&self, path: PathBuf, value: &impl Serialize) -> Result<(), String> {
        let expected = &self.documents[&path];
        let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
        if expected.as_ref() == Some(&bytes) {
            return Ok(());
        }
        let action = if expected.is_some() {
            Action::Replace
        } else {
            Action::Create
        };
        write_file(
            &Candidate {
                origin: None,
                path,
                bytes,
                category: Category::Generated,
                owner: String::new(),
                algorithm_id: None,
            },
            action,
            expected,
        )
        .map_err(|e| e.message)
    }
}

fn scan(
    folder: &Path,
    managed: &BTreeSet<String>,
    warnings: &mut Vec<PathBuf>,
) -> Result<(), String> {
    validate_path(folder)?;
    for entry in fs::read_dir(folder).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            if !(folder.join(".ccsproject").is_file()
                && matches!(
                    entry.file_name().to_str(),
                    Some("Debug" | "Release" | ".settings" | "configPkg")
                ))
                && !(folder.ends_with("project")
                    && path.ends_with("src")
                    && folder
                        .parent()
                        .is_some_and(|p| p.join(".ccsproject").is_file()))
            {
                scan(&path, managed, warnings)?;
            }
        } else if path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
            matches!(
                s.to_ascii_lowercase().as_str(),
                "c" | "cpp" | "asm" | "cfg" | "cmd"
            )
        }) && !managed.contains(&path_key(&path))
        {
            warnings.push(path);
        }
    }
    Ok(())
}
