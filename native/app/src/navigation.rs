//! Four independent UI modules; references never determine tree position.
use crate::model::{Id, Issue, PeripheralSettings, Project, Selection, Severity};
use egui::{AtomExt, IntoAtoms, RichText, Ui, collapsing_header::CollapsingState};
use simbridge_ui::{icons, theme, widgets};

#[derive(Clone, Copy)]
pub enum Action {
    AddTarget,
    AddPeripheral(Id),
    AddIoDevice,
    AddAlgorithm,
    CopyAlgorithm(Id),
    Delete(Selection),
}

#[derive(Clone, Copy, Debug, Hash)]
enum Group {
    Target,
    IoDevice,
    Algorithm,
    Code,
}

impl Group {
    fn contains(self, selection: Selection) -> bool {
        matches!(
            (self, selection),
            (
                Self::Target,
                Selection::Target(_) | Selection::Peripheral { .. }
            ) | (Self::IoDevice, Selection::IoDevice(_))
                | (Self::Algorithm, Selection::Algorithm(_))
                | (
                    Self::Code,
                    Selection::Sources
                        | Selection::BoardSources
                        | Selection::CustomFiles
                        | Selection::Generation
                        | Selection::Preview
                )
        )
    }
}

pub fn show(
    ui: &mut Ui,
    project: &Project,
    issues: &[Issue],
    selection: &mut Selection,
) -> Option<Action> {
    ui.spacing_mut().item_spacing.y = 0.;
    let visuals = &mut ui.visuals_mut().widgets;
    visuals.inactive.bg_stroke = egui::Stroke::NONE;
    visuals.hovered.bg_stroke = egui::Stroke::NONE;
    visuals.active.bg_stroke = egui::Stroke::NONE;
    let header = egui::Frame::NONE
        .fill(theme::PANEL)
        .inner_margin(egui::Margin::symmetric(6, 6))
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = 32.;
            ui.spacing_mut().button_padding = egui::vec2(8., 0.);
            if node_row(
                ui,
                Selection::Project,
                *selection == Selection::Project,
                &project.name,
                "",
                icons::FOLDER,
                node_severity(issues, Selection::Project),
            )
            .clicked()
            {
                *selection = Selection::Project;
            }
        })
        .response;
    ui.painter().hline(
        header.rect.x_range(),
        header.rect.bottom(),
        egui::Stroke::new(1., theme::DIVIDER),
    );
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(6, 6))
        .show(ui, |ui| project_tree(ui, project, issues, selection))
        .inner
}

fn project_tree(
    ui: &mut Ui,
    project: &Project,
    issues: &[Issue],
    selection: &mut Selection,
) -> Option<Action> {
    let mut action = None;
    let selection_id = ui.scope_id().with("previous-selection");
    let reveal = ui.data_mut(|data| {
        let previous = data.get_temp::<Selection>(selection_id);
        data.insert_temp(selection_id, *selection);
        (previous != Some(*selection)).then_some(*selection)
    });
    let scroll = &mut ui.spacing_mut().scroll;
    scroll.floating_allocated_width = scroll.bar_width;
    egui::ScrollArea::vertical()
        .id_salt("project-navigation")
        .show(ui, |ui| {
            let spacing = ui.spacing_mut();
            spacing.item_spacing = egui::Vec2::ZERO;
            spacing.interact_size.y = theme::ROW_HEIGHT;
            spacing.button_padding = egui::vec2(6., 0.);
            spacing.indent = 16.;
            spacing.icon_width = spacing.interact_size.y;
            spacing.indent_ends_with_horizontal_line = false;
            ui.visuals_mut().indent_has_left_vline = true;
            ui.visuals_mut().widgets.noninteractive.bg_stroke =
                egui::Stroke::new(1., theme::DIVIDER.gamma_multiply(0.55));
            group(
                ui,
                Group::Target,
                issues,
                reveal,
                &mut action,
                |ui, action| {
                    for target in &project.targets {
                        let selected = Selection::Target(target.id);
                        let mut branch = CollapsingState::load_with_default_open(
                            ui.ctx(),
                            ui.make_persistent_id(("target", target.id)),
                            false,
                        );
                        if matches!(reveal, Some(Selection::Peripheral { target: id, .. }) if id == target.id) {
                            branch.set_open(true);
                        }
                        let header = widgets::navigation_branch_header(ui, &mut branch, &target.name, |ui| {
                            let response = object_row(
                                ui,
                                selected,
                                selection,
                                &target.name,
                                target.kind.label(),
                                icons::CIRCUIT_BOARD,
                                issues,
                            );
                            response.context_menu(|ui| {
                                widgets::context_menu_style(ui);
                                if ui
                                    .add(widgets::context_menu_button(icons::ADD, "添加外设…"))
                                    .clicked()
                                {
                                    *action = Some(Action::AddPeripheral(target.id));
                                    ui.close();
                                }
                                if ui
                                    .add(widgets::context_menu_button(icons::EDIT, "重命名"))
                                    .clicked()
                                {
                                    *selection = selected;
                                    ui.close();
                                }
                                if ui
                                    .add(widgets::context_menu_button(icons::DELETE, "删除板卡…"))
                                    .clicked()
                                {
                                    *action = Some(Action::Delete(selected));
                                    ui.close();
                                }
                            });
                            false
                        });
                        branch.show_body_indented(&header, ui, |ui| {
                            for peripheral in &target.peripherals {
                                let selected = Selection::Peripheral {
                                    target: target.id,
                                    peripheral: peripheral.id,
                                };
                                let response = object_row(
                                    ui,
                                    selected,
                                    selection,
                                    &peripheral.name,
                                    "",
                                    match &peripheral.settings {
                                        PeripheralSettings::Sci(_) => icons::CABLE,
                                        PeripheralSettings::W5300(_) | PeripheralSettings::Ndk(_) => {
                                            icons::ETHERNET
                                        }
                                    },
                                    issues,
                                );
                                response.context_menu(|ui| {
                                    widgets::context_menu_style(ui);
                                    if ui
                                        .add(widgets::context_menu_button(
                                            icons::DELETE,
                                            "删除外设…",
                                        ))
                                        .clicked()
                                    {
                                        *action = Some(Action::Delete(selected));
                                        ui.close();
                                    }
                                });
                            }
                        });
                    }
                },
            );
            group(
                ui,
                Group::IoDevice,
                issues,
                reveal,
                &mut action,
                |ui, action| {
                    for device in &project.io_devices {
                        let selected = Selection::IoDevice(device.id);
                        let response = object_row(
                            ui,
                            selected,
                            selection,
                            &device.name,
                            device.channel.label(),
                            icons::PLUG,
                            issues,
                        );
                        response.context_menu(|ui| {
                            widgets::context_menu_style(ui);
                            if ui
                                .add(widgets::context_menu_button(icons::EDIT, "编辑"))
                                .clicked()
                            {
                                *selection = selected;
                                ui.close();
                            }
                            if ui
                                .add(widgets::context_menu_button(icons::DELETE, "删除通信设备…"))
                                .clicked()
                            {
                                *action = Some(Action::Delete(selected));
                                ui.close();
                            }
                        });
                    }
                },
            );
            group(
                ui,
                Group::Algorithm,
                issues,
                reveal,
                &mut action,
                |ui, action| {
                    for algorithm in &project.algorithms {
                        let selected = Selection::Algorithm(algorithm.id);
                        let response = object_row(
                            ui,
                            selected,
                            selection,
                            &algorithm.name,
                            "",
                            icons::FUNCTION,
                            issues,
                        );
                        response.context_menu(|ui| {
                            widgets::context_menu_style(ui);
                            if ui
                                .add(widgets::context_menu_button(icons::EDIT, "编辑"))
                                .clicked()
                            {
                                *selection = selected;
                                ui.close();
                            }
                            if ui
                                .add(widgets::context_menu_button(icons::COPY, "复制算法…"))
                                .clicked()
                            {
                                *action = Some(Action::CopyAlgorithm(algorithm.id));
                                ui.close();
                            }
                            if ui
                                .add(widgets::context_menu_button(icons::DELETE, "删除算法…"))
                                .clicked()
                            {
                                *action = Some(Action::Delete(selected));
                                ui.close();
                            }
                        });
                    }
                },
            );
            group(
                ui,
                Group::Code,
                issues,
                reveal,
                &mut action,
                |ui, _| {
                    for (selected, label, icon) in [
                        (Selection::Sources, "算法源码", icons::FILE_CODE),
                        (Selection::BoardSources,"板级源码",icons::CIRCUIT_BOARD),
                        (Selection::CustomFiles,"自定义文件",icons::FOLDER),
                        (Selection::Generation, "生成设置", icons::SETTINGS),
                        (Selection::Preview, "生成预览", icons::FILE_SEARCH),
                    ] {
                        object_row(ui, selected, selection, label, "", icon, issues);
                    }
                },
            );
        });
    action
}

fn group(
    ui: &mut Ui,
    group: Group,
    issues: &[Issue],
    reveal: Option<Selection>,
    action: &mut Option<Action>,
    body: impl FnOnce(&mut Ui, &mut Option<Action>),
) {
    let (label, icon, add) = match group {
        Group::Target => ("Target", icons::CPU, Some((Action::AddTarget, "添加板卡"))),
        Group::IoDevice => (
            "IoDevice",
            icons::PLUG,
            Some((Action::AddIoDevice, "添加 IoDevice")),
        ),
        Group::Algorithm => (
            "算法",
            icons::FUNCTION,
            Some((Action::AddAlgorithm, "添加算法")),
        ),
        Group::Code => ("代码", icons::CODE, None),
    };
    let severity = group_severity(issues, group);
    let mut branch = CollapsingState::load_with_default_open(
        ui.ctx(),
        ui.make_persistent_id(("module", group)),
        true,
    );
    if reveal.is_some_and(|selection| group.contains(selection)) {
        branch.set_open(true);
    }
    let header = widgets::navigation_branch_header(ui, &mut branch, label, |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some((add, tooltip)) = add {
                let response = ui.add_sized(
                    [theme::ROW_HEIGHT; 2],
                    egui::Button::new(icons::centered_glyph(icons::ADD, 16., None))
                        .frame_when_inactive(false),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, response.enabled(), tooltip)
                });
                if response
                    .on_hover_text(tooltip)
                    .on_disabled_hover_text(tooltip)
                    .clicked()
                {
                    *action = Some(add);
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let title = RichText::new(label).font(theme::section_font());
                let content = node_label(title, "", icon, theme::TEXT, severity);
                let response = widgets::navigation_row(ui, false, content);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, response.enabled(), label)
                });
                response.clicked()
            })
            .inner
        })
        .inner
    });
    branch.show_body_indented(&header, ui, |ui| body(ui, action));
    ui.add_space(4.);
}

fn object_row(
    ui: &mut Ui,
    node: Selection,
    selection: &mut Selection,
    name: &str,
    detail: &str,
    icon: &str,
    issues: &[Issue],
) -> egui::Response {
    ui.push_id(format!("{node:?}"), |ui| {
        let mut response = node_row(
            ui,
            node,
            *selection == node,
            name,
            detail,
            icon,
            node_severity(issues, node),
        );
        if let Some(issue) = issues.iter().find(|issue| issue.editor() == node) {
            response = response.on_hover_text(&issue.message);
        }
        if response.clicked() {
            *selection = node;
        }
        response
    })
    .inner
}

fn node_row(
    ui: &mut Ui,
    node: Selection,
    selected: bool,
    name: &str,
    detail: &str,
    icon: &str,
    severity: Option<Severity>,
) -> egui::Response {
    let title = if node == Selection::Project {
        RichText::new(name).font(theme::heading_font())
    } else {
        RichText::new(name)
    };
    let tint = if selected {
        theme::ACCENT
    } else {
        theme::MUTED
    };
    let mut content = node_label(title, detail, icon, tint, severity);
    if !matches!(node, Selection::Project | Selection::Target(_)) {
        // A leaf has no toggle, but its icon should line up with a sibling branch.
        let spacer = egui::vec2(ui.spacing().indent - widgets::BUTTON_ICON_GAP, 0.);
        content.push_left(egui::Atom::default().atom_size(spacer));
    }
    let response = widgets::navigation_row(ui, selected, content);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, response.enabled(), selected, name)
    });
    response.on_hover_text(if detail.is_empty() {
        name.to_owned()
    } else {
        format!("{name}\n{detail}")
    })
}

fn node_label(
    title: RichText,
    detail: &str,
    icon: &str,
    tint: egui::Color32,
    severity: Option<Severity>,
) -> egui::Atoms<'static> {
    let name = title
        .atom_grow(true)
        .atom_shrink(true)
        .atom_align(egui::Align2::LEFT_CENTER);
    let mut label = (icons::centered_glyph(icon, 16., Some(tint)), name).into_atoms();
    if !detail.is_empty() {
        label.push_right(RichText::new(detail).size(11.).color(theme::MUTED));
    }
    if let Some(severity) = severity {
        let (icon, color) = match severity {
            Severity::Warning => (icons::WARNING, theme::WARNING),
            Severity::Error => (icons::ERROR, theme::ERROR),
        };
        label.push_right(icons::centered_glyph(icon, 14., Some(color)));
    }
    label
}

fn node_severity(issues: &[Issue], node: Selection) -> Option<Severity> {
    highest_severity(
        issues
            .iter()
            .filter(|issue| {
                let editor = issue.editor();
                node == Selection::Project
                    || node == editor
                    || matches!((node, editor),
                        (Selection::Target(parent), Selection::Peripheral { target, .. }) if parent == target)
            })
            .map(|issue| issue.severity),
    )
}

fn group_severity(issues: &[Issue], group: Group) -> Option<Severity> {
    highest_severity(
        issues
            .iter()
            .filter(|issue| group.contains(issue.editor()))
            .map(|issue| issue.severity),
    )
}

fn highest_severity(values: impl Iterator<Item = Severity>) -> Option<Severity> {
    let mut result = None;
    for severity in values {
        if severity == Severity::Error {
            return Some(Severity::Error);
        }
        result = Some(severity);
    }
    result
}
