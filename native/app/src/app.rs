mod actions;
mod editing;
mod files;
mod generation;
mod jobs;
use editing::EditIntent;
use files::{FilePrompt, Transition};
use jobs::{Work, WorkResult};

// Compose the native shell; editor pages remain independent of window navigation.
use crate::{
    chrome::{self, Command},
    demo,
    dialogs::Dialog,
    messages::Messages,
    model::*,
    navigation,
    pages::{self, PageRequest, PageState},
};
use egui::{RichText, Ui};
use simbridge_ui::{icons, theme, widgets};

pub struct SimBridgeApp {
    session: crate::session::Session,
    ccs: crate::ccs::ui::Controls,
    owner: isize,
    work: Option<Work>,
    file_prompt: Option<FilePrompt>,
    pending: Option<Transition>,
    allow_close: bool,
    selected: Selection,
    page_states: std::collections::HashMap<Selection, PageState>,
    dialog: Option<Dialog>,
    edit_intent: Option<EditIntent>,
    messages: Messages,
    issues: Vec<Issue>,
    preview: Option<crate::output::Preview>,
    generation_report: Option<crate::output::CommitReport>,
    preview_stale: bool,
}

impl SimBridgeApp {
    pub fn new(owner: isize) -> Self {
        Self {
            session: crate::session::Session::new(),
            owner,
            ccs: Default::default(),
            work: None,
            file_prompt: None,
            pending: None,
            allow_close: false,
            selected: Selection::Project,
            page_states: Default::default(),
            dialog: None,
            edit_intent: None,
            messages: Messages::default(),
            issues: Vec::new(),
            preview: None,
            generation_report: None,
            preview_stale: false,
        }
    }

    fn chrome_state(&self) -> chrome::State {
        chrome::State {
            selected: self.selected,
            has_preview: self.preview.is_some(),
            generate_ready: self.preview.is_some() && !self.preview_stale,
            write_prepared: self.preview.as_ref().is_some_and(|p| !p.is_content_only()),
            cleanup: self.preview.as_ref().is_some_and(|p| p.cleanup()),
            write_tone: self
                .preview
                .as_ref()
                .filter(|_| self.selected == Selection::Preview && !self.preview_stale)
                .map_or(chrome::WriteTone::Primary, chrome::WriteTone::for_preview),
        }
    }

    fn page_heading(&self) -> (&str, Option<&str>) {
        let project = &self.session.project;
        let (name, heading, context) = match self.selected {
            Selection::Project => (None, "项目设置", None),
            Selection::Sources => (None, "算法源码", None),
            Selection::BoardSources => (None, "板级源码", None),
            Selection::CustomFiles => (None, "自定义文件", None),
            Selection::Generation => (None, "生成设置", None),
            Selection::Preview => (None, "生成预览", None),
            Selection::IoDevice(id) => (
                project.io_device(id).map(|d| d.name.as_str()),
                "IoDevice",
                None,
            ),
            Selection::Target(id) => (project.target(id).map(|t| t.name.as_str()), "板卡", None),
            Selection::Peripheral { target, peripheral } => (
                project
                    .peripheral(target, peripheral)
                    .map(|p| p.name.as_str()),
                "外设",
                project.target(target).map(|t| t.name.as_str()),
            ),
            Selection::Algorithm(id) => {
                (project.algorithm(id).map(|a| a.name.as_str()), "算法", None)
            }
        };
        (
            name.filter(|name| !name.trim().is_empty())
                .unwrap_or(heading),
            context,
        )
    }

    fn navigation_action(&mut self, action: navigation::Action, ctx: &egui::Context) {
        let request = match action {
            navigation::Action::AddTarget => PageRequest::AddTarget,
            navigation::Action::AddIoDevice => PageRequest::AddIoDevice,
            navigation::Action::AddPeripheral(id) => PageRequest::AddPeripheral(id),
            navigation::Action::AddAlgorithm => PageRequest::AddAlgorithm,
            navigation::Action::CopyAlgorithm(id) => PageRequest::CopyAlgorithm(id),
            navigation::Action::Delete(selection) => PageRequest::Delete(selection),
        };
        self.request(request, ctx);
    }
}

impl eframe::App for SimBridgeApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.poll_work(ui.ctx());
        if ui.ctx().input(|input| input.viewport().close_requested()) && !self.allow_close {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if !self.is_busy() && self.dialog.is_none() {
                self.transition(Transition::Exit, ui.ctx());
            }
        }
        let locked = self.work.is_some() || self.file_prompt.is_some() || self.dialog.is_some();
        let building = self.ccs.busy();
        self.ccs.poll(ui.ctx());
        let mut changed = false;
        let menu_blocked = locked || self.ccs.busy() || self.ccs.settings_open();
        let command = chrome::menu(ui, menu_blocked, |ui| {
            let file = self.session.path().map(|p| p.to_owned());
            changed = self.ccs.toolbar(
                ui,
                &mut self.session.project,
                self.selected,
                self.owner,
                locked,
                file.as_deref(),
            );
            chrome::view_menu(ui, &mut self.ccs.show, self.messages.open, menu_blocked)
        });
        if changed {
            self.changed();
        }
        if let Some(command) = command {
            self.command(command, ui.ctx());
        }
        let before = self.session.project.build.clone();
        self.ccs.dialogs(ui, self.owner, &mut self.session.project);
        if before != self.session.project.build {
            self.changed();
        }
        if building && !self.ccs.busy() {
            self.preview_stale = true;
        }
        let blocked = self.is_busy() || self.ccs.settings_open();
        if !blocked && self.dialog.is_none() {
            let shortcut = ui.ctx().input_mut(|input| {
                use egui::{Key, KeyboardShortcut, Modifiers};
                if input.consume_shortcut(&KeyboardShortcut::new(
                    Modifiers::COMMAND | Modifiers::SHIFT,
                    Key::S,
                )) {
                    Some(Command::SaveAs)
                } else if input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::S))
                {
                    Some(Command::Save)
                } else if input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::O))
                {
                    Some(Command::Open)
                } else if input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::N))
                {
                    Some(Command::New)
                } else {
                    None
                }
            });
            if let Some(command) = shortcut {
                self.command(command, ui.ctx());
            }
        }
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Title(format!(
                "{} — {}{}",
                crate::APP_NAME,
                self.session.project.name,
                if self.session.is_dirty() { " *" } else { "" },
            )));
        let issues = self.issues.clone();
        // Dock the status bar and tree first. Only the editor shares space with output.
        let status = egui::Panel::bottom("status")
            .resizable(false)
            .exact_size(34.)
            .frame(widgets::status_frame())
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(egui::WidgetAtom::new(icons::centered_glyph(
                                icons::SAVE,
                                13.,
                                Some(theme::MUTED),
                            )));
                            ui.label(
                                RichText::new(if self.work.is_some() {
                                    "正在处理…"
                                } else if self.session.is_dirty() {
                                    "有未保存的修改"
                                } else {
                                    if self.session.path().is_some() {
                                        "已保存"
                                    } else {
                                        "未保存"
                                    }
                                })
                                .small()
                                .color(theme::MUTED),
                            );
                        });
                    });
                });
            });
        egui::Panel::left("project-tree")
            .default_size(224.)
            .min_size(200.)
            .max_size(320.)
            .frame(widgets::navigation_frame())
            .show(ui, |ui| {
                if blocked || self.is_busy() {
                    ui.disable();
                }
                if let Some(action) =
                    navigation::show(ui, &self.session.project, &issues, &mut self.selected)
                {
                    self.navigation_action(action, ui.ctx());
                }
            });
        self.ccs.output(ui);
        if blocked || self.is_busy() {
            ui.disable();
        }
        let (title, context) = self.page_heading();
        if let Some(command) = chrome::editor_heading(ui, &self.chrome_state(), title, context) {
            self.command(command, ui.ctx());
        }
        let response = egui::CentralPanel::default()
            .frame(widgets::editor_frame())
            .show(ui, |ui| {
                if self.selected == Selection::Preview {
                    if self.is_busy() {
                        ui.disable();
                    }
                    return pages::show_preview(
                        ui,
                        &self.session.project,
                        self.page_states.entry(self.selected).or_default(),
                        self.preview.as_mut(),
                        self.generation_report.as_ref(),
                        self.preview_stale,
                    );
                }
                egui::ScrollArea::vertical()
                    .id_salt(("editor", format!("{:?}", self.selected)))
                    .show(ui, |ui| {
                        if self.is_busy() {
                            ui.disable();
                        }
                        pages::show(
                            ui,
                            &mut self.session.project,
                            self.selected,
                            self.page_states.entry(self.selected).or_default(),
                            &self.ccs.environments,
                        )
                    })
                    .inner
            })
            .inner;
        if response.edited {
            self.changed();
        }
        for request in response.requests {
            self.request(request, ui.ctx());
        }
        if self.dialog.is_none() && !self.ccs.settings_open() && !self.is_busy() {
            if let Some(issue) = self.messages.show(
                ui.ctx(),
                &self.session.project,
                &issues,
                status.response.rect.height(),
            ) {
                self.selected = issue.editor();
                let page = self.page_states.entry(self.selected).or_default();
                if self.selected == Selection::Sources {
                    if let Selection::Algorithm(id) = issue.selection {
                        page.source_algorithm = Some(id);
                    }
                }
                if let Selection::Target(id) = issue.selection {
                    page.source_target = Some(id);
                }
                page.focus_field = Some(issue.field);
                if self.selected == Selection::Preview {
                    page.preview_result = true;
                }
            }
        }
        self.file_confirmation(ui.ctx());
        let dialog_result = self
            .dialog
            .as_mut()
            .and_then(|dialog| dialog.show(ui.ctx()));
        match dialog_result {
            Some(crate::dialogs::DialogOutcome::Cancel) => {
                self.dialog = None;
                self.edit_intent = None;
            }
            Some(crate::dialogs::DialogOutcome::Submit { fields, choice }) => {
                self.finish_edit(fields, choice)
            }
            None => {}
        }
    }
}
