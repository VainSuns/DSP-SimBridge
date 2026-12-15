//! On-demand configuration messages; selecting an item locates its source.
use crate::model::{Issue, Project, Selection, Severity};
use egui::RichText;
use simbridge_ui::{icons, theme, widgets};

#[derive(Default)]
pub struct Messages {
    pub open: bool,
    filter: Option<Severity>,
}

impl Messages {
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
        egui::Window::new("配置问题")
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
                let errors = issues
                    .iter()
                    .filter(|issue| issue.severity == Severity::Error)
                    .count();
                let warnings = issues.len() - errors;
                ui.horizontal_wrapped(|ui| {
                    if widgets::tab(
                        ui,
                        self.filter.is_none(),
                        &format!("全部 ({})", issues.len()),
                    )
                    .clicked()
                    {
                        self.filter = None;
                    }
                    for (filter, icon, label, count) in [
                        (Severity::Warning, icons::WARNING, "警告", warnings),
                        (Severity::Error, icons::ERROR, "错误", errors),
                    ] {
                        if widgets::icon_tab(
                            ui,
                            self.filter == Some(filter),
                            icon,
                            &format!("{label} ({count})"),
                        )
                        .clicked()
                        {
                            self.filter = Some(filter);
                        }
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt((
                        "issue-list",
                        self.filter.as_ref().map(std::mem::discriminant),
                    ))
                    .max_height((height - 100.).max(0.))
                    .show(ui, |ui| {
                        let mut count = 0;
                        for issue in issues.iter().filter(|issue| {
                            self.filter.is_none_or(|filter| filter == issue.severity)
                        }) {
                            count += 1;
                            if count > 1 {
                                ui.separator();
                            }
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
                                        if ui
                                            .link("定位")
                                            .on_hover_text(format!("打开「{title}」的配置"))
                                            .clicked()
                                        {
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
                            ui.horizontal_top(|ui| {
                                ui.add_space(16. + ui.spacing().item_spacing.x);
                                ui.add(egui::Label::new(&issue.message).wrap());
                            });
                            ui.add_space(4.);
                        }
                        if count == 0 {
                            ui.weak(if issues.is_empty() {
                                "暂无配置问题"
                            } else if self.filter == Some(Severity::Error) {
                                "没有错误，可切换到「全部」查看警告。"
                            } else {
                                "没有警告，可切换到「全部」查看错误。"
                            });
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
