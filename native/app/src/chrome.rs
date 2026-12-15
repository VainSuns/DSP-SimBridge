//! Menus and the focused editor header for the PIL workspace.
use crate::model::Selection;
use crate::output::{Action, Preview};
use egui::{Align, Layout, MenuBar, Panel, RichText, Ui};
use simbridge_ui::{icons, theme, widgets};

#[derive(Clone, Copy, Debug)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
    AddTarget,
    AddPeripheral,
    AddAlgorithm,
    AddIoDevice,
    Copy,
    Delete,
    Validate,
    Preview,
    Generate,
    Cleanup,
    Project,
    Messages,
    About,
    Exit,
    ResetDemo,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WriteTone {
    Primary,
    Warning,
    Danger,
}

impl WriteTone {
    pub fn for_action(action: Action, choices: &[Action]) -> Self {
        match action {
            Action::Remove => Self::Danger,
            Action::Archive | Action::Replace => Self::Warning,
            // Migration offers Keep only when the destination already exists.
            Action::Migrate if choices.contains(&Action::Keep) => Self::Warning,
            _ => Self::Primary,
        }
    }

    pub fn for_preview(preview: &Preview) -> Self {
        if preview.is_content_only() {
            return Self::Primary;
        }
        let mut tone = Self::Primary;
        for file in &preview.files {
            let next = Self::for_action(file.action, &file.choices);
            if next > tone && !preview.retained(&file.candidate.path) {
                tone = next;
                if tone == Self::Danger {
                    break;
                }
            }
        }
        tone
    }

    pub fn button(self, icon: &str, label: &'static str) -> egui::Button<'static> {
        match self {
            Self::Primary => widgets::primary_button((icons::toolbar_glyph(icon), label)),
            Self::Warning => widgets::warning_button((
                icons::centered_glyph(icon, 16., Some(theme::WARNING)),
                label,
            )),
            Self::Danger => widgets::danger_button((
                icons::centered_glyph(icon, 16., Some(theme::ERROR)),
                label,
            )),
        }
    }
}

pub struct State {
    pub selected: Selection,
    pub has_preview: bool,
    pub generate_ready: bool,
    pub write_prepared: bool,
    pub cleanup: bool,
    pub write_tone: WriteTone,
}

pub fn menu(
    ui: &mut Ui,
    blocked: bool,
    build_and_view: impl FnOnce(&mut Ui) -> Option<Command>,
) -> Option<Command> {
    let mut command = None;
    Panel::top("menu-bar")
        .resizable(false)
        .frame(widgets::menu_bar_frame())
        .show(ui, |ui| {
            MenuBar::new().ui(ui, |ui| {
                ui.spacing_mut().button_padding.x = 8.;
                ui.spacing_mut().item_spacing.x = 2.;
                ui.add_enabled_ui(!blocked, |ui| {
                    ui.menu_button("文件", |ui| {
                        widgets::context_menu_style(ui);
                        for (label, icon, shortcut, action) in [
                            ("新建项目", icons::FILE_PLUS, "Ctrl+N", Command::New),
                            ("打开项目…", icons::FOLDER_OPEN, "Ctrl+O", Command::Open),
                            ("保存", icons::SAVE, "Ctrl+S", Command::Save),
                            ("另存为…", icons::SAVE_ALL, "Ctrl+Shift+S", Command::SaveAs),
                        ] {
                            if ui
                                .add(
                                    widgets::context_menu_button(icon, label)
                                        .shortcut_text(shortcut),
                                )
                                .clicked()
                            {
                                command = Some(action);
                                ui.close();
                            }
                        }
                        ui.separator();
                        if menu_item(ui, icons::LOG_OUT, "退出") {
                            command = Some(Command::Exit);
                        }
                    });
                    ui.menu_button("项目", |ui| {
                        widgets::context_menu_style(ui);
                        for (icon, label, action) in [
                            (icons::CPU, "添加板卡…", Command::AddTarget),
                            (icons::PLUG, "添加 IoDevice…", Command::AddIoDevice),
                            (icons::FUNCTION, "添加算法…", Command::AddAlgorithm),
                        ] {
                            if menu_item(ui, icon, label) {
                                command = Some(action);
                            }
                        }
                        ui.separator();
                        for (icon, label, action) in [
                            (icons::SETTINGS, "项目设置", Command::Project),
                            (icons::CHECK, "检查配置", Command::Validate),
                            (icons::FILE_SEARCH, "生成预览", Command::Preview),
                            (icons::DELETE, "清理过期文件…", Command::Cleanup),
                        ] {
                            if menu_item(ui, icon, label) {
                                command = Some(action);
                            }
                        }
                    });
                });
                command = build_and_view(ui).or(command);
                ui.add_enabled_ui(!blocked, |ui| {
                    ui.menu_button("帮助", |ui| {
                        widgets::context_menu_style(ui);
                        if menu_item(ui, icons::INFO, &format!("关于 {}", crate::APP_NAME)) {
                            command = Some(Command::About);
                        }
                        ui.separator();
                        if menu_item(ui, icons::FOLDER_OPEN, "载入示例项目") {
                            command = Some(Command::ResetDemo);
                        }
                    });
                });
            });
        });
    command
}

pub fn view_menu(
    ui: &mut Ui,
    output: &mut bool,
    mut messages: bool,
    blocked: bool,
) -> Option<Command> {
    let mut command = None;
    ui.menu_button("视图", |ui| {
        widgets::context_menu_style(ui);
        view_toggle(ui, true, output, "构建输出");
        if view_toggle(ui, !blocked, &mut messages, "配置问题") {
            command = Some(Command::Messages);
        }
    });
    command
}

fn view_toggle(ui: &mut Ui, enabled: bool, open: &mut bool, label: &str) -> bool {
    let background = ui.painter().add(egui::Shape::Noop);
    let row = ui.add_enabled(enabled, egui::Checkbox::new(open, label));
    if row.hovered() || row.has_focus() {
        ui.painter().set(
            background,
            egui::Shape::rect_filled(row.rect, 4., theme::SURFACE),
        );
    }
    if row.changed() {
        ui.close();
    }
    row.changed()
}

pub fn editor_heading(
    ui: &mut Ui,
    state: &State,
    title: &str,
    context: Option<&str>,
) -> Option<Command> {
    let mut command = None;
    Panel::top("editor-heading")
        .resizable(false)
        .frame(
            widgets::editor_frame()
                .stroke(egui::Stroke::new(1., theme::DIVIDER.gamma_multiply(0.65))),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let deletable = matches!(
                        state.selected,
                        Selection::Target(_)
                            | Selection::Peripheral { .. }
                            | Selection::IoDevice(_)
                            | Selection::Algorithm(_)
                    );
                    if deletable {
                        widgets::icon_menu(ui, icons::ELLIPSIS, "更多操作", |ui| {
                            if menu_item(ui, icons::DELETE, "删除…") {
                                command = Some(Command::Delete);
                            }
                        });
                    }
                    match state.selected {
                        Selection::Algorithm(_) => {
                            if ui.add(widgets::icon_button(icons::COPY, "复制")).clicked() {
                                command = Some(Command::Copy);
                            }
                        }
                        Selection::Target(_) => {
                            if ui
                                .add(widgets::icon_button(icons::ADD, "添加外设"))
                                .clicked()
                            {
                                command = Some(Command::AddPeripheral);
                            }
                        }
                        Selection::Generation => {
                            if ui
                                .add(widgets::primary_button((
                                    icons::toolbar_glyph(icons::FILE_SEARCH),
                                    "生成预览",
                                )))
                                .clicked()
                            {
                                command = Some(Command::Preview);
                            }
                        }
                        Selection::Preview => {
                            if state.has_preview
                                && ui
                                    .add_enabled(
                                        state.generate_ready,
                                        state.write_tone.button(
                                            if state.cleanup {
                                                icons::DELETE
                                            } else {
                                                icons::FILE_OUTPUT
                                            },
                                            if state.cleanup {
                                                "确认清理"
                                            } else if state.write_prepared {
                                                "写入文件"
                                            } else {
                                                "生成文件…"
                                            },
                                        ),
                                    )
                                    .on_disabled_hover_text(if state.generate_ready {
                                        "请等待当前操作完成"
                                    } else {
                                        "请先重新预览，确认最新文件状态"
                                    })
                                    .clicked()
                            {
                                command = Some(Command::Generate);
                            }
                            let (icon, label) = if state.has_preview {
                                (icons::REFRESH, "重新预览")
                            } else {
                                (icons::FILE_SEARCH, "生成预览")
                            };
                            let refresh = if state.generate_ready {
                                widgets::icon_button(icon, label)
                            } else {
                                widgets::primary_button((icons::toolbar_glyph(icon), label))
                            };
                            if ui.add(refresh).clicked() {
                                command = Some(Command::Preview);
                            }
                        }
                        _ => {}
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let mut font = theme::heading_font();
                        font.size = 19.;
                        ui.add(egui::Label::new(RichText::new(title).font(font)).truncate());
                        if let Some(context) = context {
                            ui.add(
                                egui::Label::new(RichText::new(context).color(theme::MUTED))
                                    .truncate(),
                            );
                        }
                    });
                });
            });
        });
    command
}

fn menu_item(ui: &mut Ui, icon: &str, label: &str) -> bool {
    if ui.add(widgets::context_menu_button(icon, label)).clicked() {
        ui.close();
        true
    } else {
        false
    }
}
