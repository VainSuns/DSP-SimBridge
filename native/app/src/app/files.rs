//! Project file workflow; blocking dialogs and storage stay off the render thread.
use super::*;
use crate::{file_picker, project_file};
use std::path::PathBuf;

pub(super) enum Transition {
    New,
    Loaded(Project, Option<PathBuf>, bool),
    Exit,
}

pub(super) enum FilePrompt {
    Unsaved,
    SaveDraft { save_as: bool },
}

impl SimBridgeApp {
    pub(super) fn is_busy(&self) -> bool {
        self.work.is_some() || self.file_prompt.is_some() || self.ccs.busy()
    }

    pub(super) fn transition(&mut self, next: Transition, ctx: &egui::Context) {
        if self.session.is_dirty() {
            self.pending = Some(next);
            self.file_prompt = Some(FilePrompt::Unsaved);
        } else {
            self.apply_transition(next, ctx);
        }
    }

    pub(super) fn apply_transition(&mut self, next: Transition, ctx: &egui::Context) {
        match next {
            Transition::Exit => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            Transition::New => self.session = crate::session::Session::new(),
            Transition::Loaded(project, path, needs_save) => {
                self.session.replace(project, path);
                if needs_save {
                    self.session.mark_edited();
                }
            }
        }
        self.selected = Selection::Project;
        self.page_states.clear();
        self.messages = Messages::default();
        self.dialog = None;
        if let Some(a) = self
            .session
            .project
            .algorithms
            .iter()
            .find(|a| a.source.mode == crate::model::SourceMode::ExternalReference)
        {
            self.selected = Selection::Sources;
            let page = self.page_states.entry(Selection::Sources).or_default();
            page.source_algorithm = Some(a.id);
            page.focus_field = Some("source_mode");
            self.dialog = Some(Dialog::information(
                "请重新选择算法源码",
                "引用外部源码已停用，请为原引用的算法选择源码方式。",
            ));
        }
        self.edit_intent = None;
        self.issues.clear();
        self.preview = None;
        self.generation_report = None;
        self.preview_stale = false;
    }

    pub(super) fn open_project(&mut self, ctx: &egui::Context) {
        let suggested = self.session.path().map(PathBuf::from).unwrap_or_default();
        let owner = self.owner;
        self.spawn_work(ctx, move || {
            let Some(path) = file_picker::pick(false, &suggested, owner)? else {
                return Ok(WorkResult::Cancelled);
            };
            let loaded = project_file::load_status(&path)?;
            Ok(WorkResult::Loaded(loaded.project, path, loaded.needs_save))
        });
    }

    pub(super) fn browse_path(&mut self, request: PageRequest, ctx: &egui::Context) {
        let suggested = if let PageRequest::BrowseBoard(id) = request {
            self.session
                .project
                .target(id)
                .map(|t| PathBuf::from(&t.board_source.path))
                .unwrap_or_default()
        } else if let PageRequest::BrowseCmd(id) = request {
            self.session
                .project
                .target(id)
                .and_then(|t| t.ccs.custom_cmd.as_ref())
                .map(PathBuf::from)
                .unwrap_or_default()
        } else if let PageRequest::BrowseSource(id) = request {
            self.session
                .project
                .algorithm(id)
                .map(|a| PathBuf::from(&a.source.path))
                .unwrap_or_default()
        } else {
            PathBuf::new()
        };
        let owner = self.owner;
        self.spawn_work(ctx, move || {
            let chosen = match request {
                PageRequest::AddCustom(id) => {
                    let paths = file_picker::custom(owner)?;
                    if paths.is_empty() {
                        return Ok(WorkResult::Cancelled);
                    }
                    let files = paths
                        .iter()
                        .map(|path| {
                            let source_path = crate::project_paths::normalize_path(
                                path.to_str().ok_or("路径包含无效字符。")?,
                            )?;
                            let init = if crate::sources::init::is_c(&source_path) {
                                crate::sources::init::recommend(&crate::sources::init::read(
                                    &source_path,
                                )?)
                            } else {
                                None
                            };
                            Ok(crate::model::CustomFile {
                                source_path,
                                directory: "custom".into(),
                                init,
                            })
                        })
                        .collect::<Result<Vec<_>, String>>()?;
                    return Ok(WorkResult::CustomFiles(id, files));
                }
                PageRequest::BrowseCmd(_) => file_picker::linker_cmd(&suggested, owner)?,
                PageRequest::BrowseSource(_) | PageRequest::BrowseBoard(_) => {
                    file_picker::source(&suggested, owner)?
                }
                _ => file_picker::directory(owner)?,
            };
            let Some(path) = chosen else {
                return Ok(WorkResult::Cancelled);
            };
            let normalized =
                crate::project_paths::normalize_path(path.to_str().ok_or("路径包含无效字符。")?)?;
            Ok(WorkResult::Chosen(request, normalized.into()))
        });
    }

    pub(super) fn save_project(&mut self, save_as: bool, ctx: &egui::Context) {
        self.validate_project(Some(save_as), ctx);
    }
    pub(super) fn write_project(&mut self, save_as: bool, ctx: &egui::Context) {
        let existing = self.session.path().map(PathBuf::from);
        let project = self.session.project.clone();
        let owner = self.owner;
        self.spawn_work(ctx, move || {
            let path = if let Some(path) = existing.as_ref().filter(|_| !save_as) {
                path.clone()
            } else {
                let suggested = existing
                    .clone()
                    .unwrap_or_else(|| "pil_workbench_project.json".into());
                let Some(path) = file_picker::pick(true, &suggested, owner)? else {
                    return Ok(WorkResult::Cancelled);
                };
                path
            };
            let copy = project_file::save_from(&path, existing.as_deref(), project)?;
            Ok(WorkResult::Saved(path, copy))
        });
    }

    pub(super) fn file_confirmation(&mut self, ctx: &egui::Context) {
        let Some(prompt) = &self.file_prompt else {
            return;
        };
        let mut choice = None;
        let modal = egui::Modal::new(egui::Id::unique("project-file-confirm"))
            .frame(widgets::dialog_frame())
            .show(ctx, |ui| {
                let unsaved = matches!(prompt, FilePrompt::Unsaved);
                let title = if unsaved {
                    "保存当前修改？"
                } else {
                    "仍要保存工程配置？"
                };
                crate::dialogs::heading(ui, 400., icons::WARNING, theme::WARNING, title);
                crate::dialogs::body(ui, |ui| {
                    let name = self.session.project.name.trim();
                    let name = if name.is_empty() {
                        "未命名项目"
                    } else {
                        name
                    };
                    ui.add(
                        egui::Label::new(RichText::new(name).font(theme::section_font())).wrap(),
                    );
                    if unsaved {
                        ui.label("当前项目有未保存的修改。选择「不保存」将丢弃这些修改。");
                    } else {
                        let errors = self
                            .issues
                            .iter()
                            .filter(|i| i.severity == Severity::Error)
                            .count();
                        ui.label(format!(
                            "配置检查发现 {} 个错误、{} 个警告。",
                            errors,
                            self.issues.len() - errors
                        ));
                        ui.weak("可取消保存并在「配置问题」中定位。");
                    }
                });
                widgets::dialog_buttons(ui, |ui| {
                    let size = [80., theme::ROW_HEIGHT];
                    if ui.add_sized(size, egui::Button::new("取消")).clicked() {
                        choice = Some(0);
                    }
                    if unsaved
                        && ui
                            .add_sized(size, widgets::danger_button("不保存"))
                            .clicked()
                    {
                        choice = Some(1);
                    }
                    let save = if unsaved {
                        widgets::primary_button("保存")
                    } else {
                        widgets::warning_button("仍然保存")
                    };
                    if ui.add_sized(size, save).clicked() {
                        choice = Some(if unsaved { 2 } else { 3 });
                    }
                });
            });
        if modal.should_close() && choice.is_none() {
            choice = Some(0);
        }
        if let Some(choice) = choice {
            let prompt = self.file_prompt.take().unwrap();
            match choice {
                1 => {
                    if let Some(next) = self.pending.take() {
                        self.apply_transition(next, ctx);
                    }
                }
                2 => self.save_project(false, ctx),
                3 => {
                    if let FilePrompt::SaveDraft { save_as } = prompt {
                        self.write_project(save_as, ctx);
                    }
                }
                _ => self.pending = None,
            }
        }
    }
}
