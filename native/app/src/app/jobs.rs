//! One background operation at a time; apply completed results to the current session.
use super::*;
use crate::project_file;
use std::{path::PathBuf, sync::mpsc};

pub(super) enum WorkResult {
    Loaded(Project, PathBuf, bool),
    Saved(PathBuf, Option<Project>),
    Cancelled,
    Chosen(PageRequest, PathBuf),
    CustomFiles(crate::model::Id, Vec<crate::model::CustomFile>),
    Validated(Vec<Issue>, Option<bool>),
    Previewed(crate::output::Preview),
    Generated(crate::output::CommitReport, bool),
}

pub(super) struct Work {
    result: mpsc::Receiver<Result<WorkResult, String>>,
}

impl SimBridgeApp {
    pub(super) fn spawn_work(
        &mut self,
        ctx: &egui::Context,
        work: impl FnOnce() -> Result<WorkResult, String> + Send + 'static,
    ) {
        if self.work.is_some() {
            return;
        }
        let (send, receive) = mpsc::channel();
        let context = ctx.clone();
        match std::thread::Builder::new()
            .name("project-operation".into())
            .spawn(move || {
                let _ = send.send(work());
                context.request_repaint();
            }) {
            Ok(_) => self.work = Some(Work { result: receive }),
            Err(error) => {
                self.pending = None;
                self.dialog = Some(Dialog::failure("无法执行操作", error.to_string()));
            }
        }
    }

    pub(super) fn poll_work(&mut self, ctx: &egui::Context) {
        let result = match &self.work {
            Some(work) => match work.result.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("操作意外结束，当前工程保持不变。".into()))
                }
            },
            None => return,
        };
        let Some(result) = result else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        };
        self.work = None;
        match result {
            Ok(WorkResult::Loaded(project, path, changed)) => {
                self.transition(Transition::Loaded(project, Some(path), changed), ctx);
            }
            Ok(WorkResult::Saved(path, copy)) => {
                if let Some(project) = copy {
                    self.session.replace(project, Some(path));
                    self.preview = None;
                    self.preview_stale = false;
                    self.generation_report = None;
                    self.issues.clear();
                } else {
                    self.session.saved(path);
                }
                if let Some(next) = self.pending.take() {
                    // Saving may have replaced the file selected for opening.
                    if let Transition::Loaded(_, Some(path), _) = next {
                        self.spawn_work(ctx, move || {
                            let loaded = project_file::load_status(&path)?;
                            Ok(WorkResult::Loaded(loaded.project, path, loaded.needs_save))
                        });
                    } else {
                        self.apply_transition(next, ctx);
                    }
                }
            }
            Ok(WorkResult::Validated(issues, save_as)) => {
                self.issues = issues;
                if let Some(save_as) = save_as {
                    if self.issues.is_empty() {
                        self.write_project(save_as, ctx);
                    } else {
                        self.file_prompt = Some(FilePrompt::SaveDraft { save_as });
                        self.messages.open = true;
                    }
                } else {
                    self.messages.open = true;
                }
            }
            Ok(WorkResult::Previewed(preview)) => {
                self.issues.clear();
                let state = self.page_states.entry(Selection::Preview).or_default();
                state.preview_result = false;
                state.edited_since_preview = false;
                state.preview_selected = state
                    .preview_selected
                    .min(preview.files.len().saturating_sub(1));
                self.preview = Some(preview);
                self.preview_stale = false;
                self.generation_report = None;
            }
            Ok(WorkResult::Generated(report, cleanup)) => {
                if report.success && !cleanup {
                    self.ccs.auto(&self.session.project, self.session.path());
                }
                self.generation_report = Some(report);
                self.preview_stale = true;
                self.page_states
                    .entry(Selection::Preview)
                    .or_default()
                    .preview_result = true;
            }
            Ok(WorkResult::CustomFiles(id, files)) => {
                if let Some(t) = self.session.project.targets.iter_mut().find(|t| t.id == id) {
                    t.custom_files.extend(files);
                    self.changed();
                }
            }
            Ok(WorkResult::Chosen(request, path)) => {
                let path = path.to_string_lossy().into_owned();
                match request {
                    PageRequest::BrowseDsp => self.session.project.dsp_output = path,
                    PageRequest::BrowseSfun => self.session.project.sfun_output = path,
                    PageRequest::BrowseCmd(id) => {
                        if let Some(t) =
                            self.session.project.targets.iter_mut().find(|t| t.id == id)
                        {
                            t.ccs.custom_cmd = Some(path);
                        }
                    }
                    PageRequest::BrowseBoard(id) => {
                        if let Some(t) =
                            self.session.project.targets.iter_mut().find(|t| t.id == id)
                        {
                            t.board_source.path = path;
                        }
                    }
                    PageRequest::BrowseSource(id) => {
                        if let Some(a) = self
                            .session
                            .project
                            .algorithms
                            .iter_mut()
                            .find(|a| a.id == id)
                        {
                            a.source.path = path;
                        }
                    }
                    _ => {}
                }
                self.changed();
            }
            Ok(WorkResult::Cancelled) => self.pending = None,
            Err(error) => {
                self.pending = None;
                self.dialog = Some(Dialog::failure("操作失败", error));
            }
        }
    }
}
