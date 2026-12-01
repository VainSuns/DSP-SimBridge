//! In-memory project session. File operations commit their results here only after success.
use crate::model::{Id, Issue, Project, Selection, Severity};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub struct Session {
    pub project: Project,
    path: Option<PathBuf>,
    dirty: bool,
    output_names: BTreeMap<Id, BTreeSet<String>>,
}

impl Session {
    pub fn new() -> Self {
        Self {
            project: Project {
                name: "未命名项目".into(),
                dsp_output: String::new(),
                sfun_output: String::new(),
                targets: Vec::new(),
                algorithms: Vec::new(),
                io_devices: Vec::new(),
            },
            path: None,
            dirty: false,
            output_names: BTreeMap::new(),
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_edited(&mut self) {
        crate::interface::refresh_hashes(&mut self.project);
        self.dirty = true;
    }

    pub fn replace(&mut self, mut project: Project, path: Option<PathBuf>) {
        crate::interface::refresh_hashes(&mut project);
        self.project = project;
        self.output_names.clear();
        self.record_output_names();
        self.path = path;
        self.dirty = false;
    }

    /// Called only after the current project has been saved successfully.
    pub fn saved(&mut self, path: PathBuf) {
        crate::interface::refresh_hashes(&mut self.project);
        self.record_output_names();
        self.path = Some(path);
        self.dirty = false;
    }
    pub fn record_output_names(&mut self) {
        for a in &self.project.algorithms {
            if crate::interface::validate_name(&a.generated_name).is_ok() {
                self.output_names
                    .entry(a.id)
                    .or_default()
                    .insert(a.generated_name.clone());
            }
        }
    }

    pub fn legacy_output_warnings(&self) -> Vec<Issue> {
        self.output_names
            .iter()
            .flat_map(|(id, names)| {
                let current = self.project.algorithm(*id);
                names
                    .iter()
                    .filter(move |old| current.is_none_or(|a| a.generated_name != **old))
                    .map(move |old| Issue {
                        severity: Severity::Warning,
                        selection: current
                            .map(|a| Selection::Algorithm(a.id))
                            .unwrap_or(Selection::Generation),
                        field: if current.is_some() {
                            "generated_name"
                        } else {
                            "output"
                        },
                        message: format!("“{old}”已重命名或删除；其旧生成文件不会自动移除。"),
                    })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_and_delete_report_old_output_names_until_the_project_is_replaced() {
        let mut session = Session::new();
        session.replace(crate::demo::project(), None);
        session.project.algorithms[0].generated_name = "renamed_loop".into();
        session.mark_edited();
        assert_eq!(session.legacy_output_warnings().len(), 1);
        assert!(
            session.legacy_output_warnings()[0]
                .message
                .contains("current_loop")
        );
        session.saved("project.json".into());
        session.project.algorithms.remove(0);
        session.mark_edited();
        assert_eq!(session.legacy_output_warnings().len(), 2);
        assert!(
            session
                .legacy_output_warnings()
                .iter()
                .all(|i| i.selection == Selection::Generation)
        );
        session.replace(Session::new().project, None);
        assert!(session.legacy_output_warnings().is_empty());
    }

    #[test]
    fn editing_refreshes_hash_before_preview_so_saving_does_not_change_the_snapshot() {
        let mut session = Session::new();
        session.replace(crate::demo::project(), None);
        session.project.algorithms[0].inputs[0].dimension = 3;
        session.mark_edited();
        let snapshot = session.project.clone();
        assert_eq!(
            snapshot.algorithms[0].interface_hash,
            crate::interface::report(&snapshot.algorithms[0])
                .unwrap()
                .hash
        );
        session.saved("project.json".into());
        assert_eq!(session.project, snapshot);
    }

    #[test]
    fn unsaved_project_can_be_clean_or_edited() {
        let mut session = Session::new();
        assert_eq!(session.project.name, "未命名项目");
        assert!(session.project.targets.is_empty());
        assert!(session.project.algorithms.is_empty());
        assert!(session.project.dsp_output.is_empty());
        assert!(session.project.sfun_output.is_empty());
        assert!(session.path().is_none());
        assert!(!session.is_dirty());

        session.project.name = "控制测试".into();
        session.mark_edited();
        assert!(session.path().is_none());
        assert!(session.is_dirty());
    }

    #[test]
    fn successful_save_and_save_as_keep_the_project_and_clear_dirty() {
        let mut session = Session::new();
        session.project.name = "控制测试".into();
        session.mark_edited();
        let project = session.project.clone();
        let first = PathBuf::from("project.json");
        session.saved(first.clone());
        assert_eq!(session.path(), Some(first.as_path()));
        assert_eq!(session.project, project);
        assert!(!session.is_dirty());

        session.mark_edited();
        assert_eq!(session.path(), Some(first.as_path()));
        assert!(session.is_dirty());
        let second = PathBuf::from("copy.json");
        session.saved(second.clone());
        assert_eq!(session.path(), Some(second.as_path()));
        assert_eq!(session.project, project);
        assert!(!session.is_dirty());
    }

    #[test]
    fn replace_after_open_or_new_discards_previous_session_state() {
        let mut session = Session::new();
        session.saved(PathBuf::from("previous.json"));
        session.mark_edited();

        let mut opened = Session::new().project;
        opened.name = "打开的项目".into();
        let path = PathBuf::from("opened.json");
        session.replace(opened.clone(), Some(path.clone()));
        assert_eq!(session.project, opened);
        assert_eq!(session.path(), Some(path.as_path()));
        assert!(!session.is_dirty());

        session.mark_edited();
        let empty = Session::new().project;
        session.replace(empty.clone(), None);
        assert_eq!(session.project, empty);
        assert!(session.path().is_none());
        assert!(!session.is_dirty());
    }
}
