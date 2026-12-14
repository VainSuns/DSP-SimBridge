//! In-memory project session. File operations commit their results here only after success.
use crate::model::Project;
use std::path::{Path, PathBuf};

pub struct Session {
    pub project: Project,
    path: Option<PathBuf>,
    dirty: bool,
}

impl Session {
    pub fn new() -> Self {
        Self {
            project: Project::new(),
            path: None,
            dirty: false,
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
        self.path = path;
        self.dirty = false;
    }

    /// Called only after the current project has been saved successfully.
    pub fn saved(&mut self, path: PathBuf) {
        crate::interface::refresh_hashes(&mut self.project);
        self.path = Some(path);
        self.dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn successful_save_keeps_the_project_and_clears_dirty() {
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
