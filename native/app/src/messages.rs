//! On-demand configuration messages; selecting an item locates its source.
use crate::model::{Issue, Project, Selection, Severity};
use egui::{RichText, Ui};
use simbridge_ui::{icons, theme, widgets};

#[derive(Default)]
pub struct Messages {
    pub open: bool,
    filter: Option<Severity>,
}

impl Messages {
    pub fn button(&mut self, ui: &mut Ui, issues: &[Issue]) {
        let color = if issues.iter().any(|issue| issue.severity == Severity::Error) {
            theme::ERROR
        } else if issues.is_empty() {
            theme::MUTED
        } else {
            theme::WARNING
        };
        let label = if issues.is_empty() {
            "消息".to_owned()
        } else {
            format!("消息 {}", issues.len())
        };
        if ui
            .add(
                egui::Button::new((
                    icons::centered_glyph(icons::MESSAGES, 14., Some(color)),
                    RichText::new(label).color(color),
                ))
                .small()
                .gap(5.)
                .min_size(egui::vec2(24., 22.))
                .frame_when_inactive(self.open)
                .selected(self.open),
            )
            .clicked()
        {
            self.open = !self.open;
        }
    }

    pub fn show<'a>(
        &mut self,
        ctx: &egui::Context,
        project: &Project,
        issues: &'a [Issue],
        status_height: f32,
    ) -> Option<&'a Issue> {
        if !self.open {
            return None;
        }
        let mut open = self.open;
        let mut selected = None;
        let height = (ctx.content_rect().height() - status_height - 24.).clamp(0., 420.);
        egui::Window::new("消息")
            .id(egui::Id::unique("configuration-messages"))
            .open(&mut open)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-12., -status_height - 8.])
            .default_width(440.0_f32.min(ctx.content_rect().width() - 24.))
            .max_height(height)
            .resizable(false)
            .collapsible(false)
            .frame(widgets::dialog_frame())
            .title_frame(widgets::window_title_frame())
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (filter, label) in [
                        (None, "全部"),
                        (Some(Severity::Warning), "警告"),
                        (Some(Severity::Error), "错误"),
                    ] {
                        if widgets::tab(ui, self.filter == filter, label).clicked() {
                            self.filter = filter;
                        }
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height((height - 100.).max(0.))
                    .show(ui, |ui| {
                        let mut count = 0;
                        for issue in issues.iter().filter(|issue| {
                            self.filter.is_none_or(|filter| filter == issue.severity)
                        }) {
                            count += 1;
                            let (icon, color, severity) = match issue.severity {
                                Severity::Warning => (icons::WARNING, theme::WARNING, "警告"),
                                Severity::Error => (icons::ERROR, theme::ERROR, "错误"),
                            };
                            let title = issue_title(project, issue);
                            ui.horizontal(|ui| {
                                ui.add(egui::WidgetAtom::new(icons::centered_glyph(
                                    icon,
                                    16.,
                                    Some(color),
                                )))
                                .on_hover_text(severity);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("定位").clicked() {
                                            selected = Some(issue);
                                        }
                                        ui.with_layout(
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&title).strong(),
                                                    )
                                                    .truncate(),
                                                )
                                                .on_hover_text(&title);
                                            },
                                        );
                                    },
                                );
                            });
                            ui.add(
                                egui::Label::new(RichText::new(&issue.message).color(theme::MUTED))
                                    .wrap(),
                            );
                            ui.add_space(4.);
                            ui.separator();
                        }
                        if count == 0 {
                            ui.label("暂无消息");
                        }
                    });
            });
        self.open = open && selected.is_none();
        selected
    }
}

fn issue_title(project: &Project, issue: &Issue) -> String {
    let (section, name) = match issue.selection {
        Selection::Project => ("项目设置", Some(project.name.as_str())),
        Selection::Target(id) => (
            "板卡",
            project.target(id).map(|target| target.name.as_str()),
        ),
        Selection::Peripheral { target, peripheral } => {
            let name = project
                .peripheral(target, peripheral)
                .map(|peripheral| peripheral.name.as_str());
            if let (Some(board), Some(name)) = (project.target(target), name)
                && !name.is_empty()
                && !board.name.is_empty()
            {
                return format!("{} · {name}", board.name);
            }
            ("外设", name)
        }
        Selection::IoDevice(id) => (
            "IoDevice",
            project.io_device(id).map(|device| device.name.as_str()),
        ),
        Selection::Algorithm(id) => {
            let section = match (issue.editor(), issue.field) {
                (Selection::Sources, _) => "算法源码",
                (_, "input") => "输入变量",
                (_, "output") => "输出变量",
                _ => "算法",
            };
            let algorithm = project.algorithm(id);
            if let Some(algorithm) = algorithm
                && !algorithm.name.is_empty()
                && !algorithm.generated_name.is_empty()
                && project
                    .algorithms
                    .iter()
                    .any(|other| other.id != id && other.name == algorithm.name)
            {
                return format!(
                    "{section} · {} ({})",
                    algorithm.name, algorithm.generated_name
                );
            }
            (
                section,
                algorithm.map(|algorithm| {
                    if algorithm.name.is_empty() {
                        algorithm.generated_name.as_str()
                    } else {
                        algorithm.name.as_str()
                    }
                }),
            )
        }
        Selection::Sources => ("算法源码", None),
        Selection::BoardSources => ("板级源码", None),
        Selection::CustomFiles => ("自定义文件", None),
        Selection::Generation => ("生成设置", None),
        Selection::Preview => ("生成预览", None),
    };
    match name.filter(|name| !name.trim().is_empty()) {
        Some(name) => format!("{section} · {name}"),
        None => section.into(),
    }
}
