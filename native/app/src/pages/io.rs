use super::{PageState, fields};
use crate::model::{Variable, VariableType};
use egui::{ComboBox, Ui};
use simbridge_ui::{icons, table, theme, widgets};

fn move_button(ui: &mut Ui, enabled: bool, icon: &str, label: &str, reason: &str) -> bool {
    let response = ui
        .add_enabled(enabled, widgets::icon_button(icon, ""))
        .on_hover_text(label)
        .on_disabled_hover_text(if enabled { label } else { reason });
    widgets::label_icon(&response, label);
    response.clicked()
}

pub fn show(
    ui: &mut Ui,
    inputs: &mut Vec<Variable>,
    outputs: &mut Vec<Variable>,
    state: &mut PageState,
) -> bool {
    let mut add = false;
    let mut remove = false;
    let mut move_by = 0isize;
    match state.focus_field {
        Some("input") => state.show_outputs = false,
        Some("output") => state.show_outputs = true,
        _ => {}
    }
    ui.horizontal(|ui| {
        let input = widgets::tab(ui, !state.show_outputs, &format!("输入 ({})", inputs.len()));
        fields::focus(&input, "input", state);
        if input.clicked() {
            state.show_outputs = false;
        }
        let output = widgets::tab(ui, state.show_outputs, &format!("输出 ({})", outputs.len()));
        fields::focus(&output, "output", state);
        if output.clicked() {
            state.show_outputs = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (count, selected) = if state.show_outputs {
                (outputs.len(), state.output_selected)
            } else {
                (inputs.len(), state.input_selected)
            };
            ui.menu_button((icons::toolbar_glyph(icons::ELLIPSIS), "更多"), |ui| {
                widgets::context_menu_style(ui);
                if ui
                    .add_enabled(
                        count > 1 && selected.is_some_and(|index| index < count),
                        widgets::context_menu_button(icons::DELETE, "删除变量"),
                    )
                    .on_disabled_hover_text(if count <= 1 {
                        "至少保留一个变量"
                    } else {
                        "请先选择变量"
                    })
                    .clicked()
                {
                    remove = true;
                    ui.close();
                }
            });
            add = ui
                .add(widgets::icon_button(icons::ADD, "添加变量"))
                .clicked();
            ui.add_space(theme::GROUP_GAP);
            let has_selection = selected.is_some_and(|index| index < count);
            if move_button(
                ui,
                selected.is_some_and(|index| index < count && index + 1 < count),
                icons::ARROW_DOWN,
                "下移所选变量",
                if has_selection {
                    "已是最后一个变量"
                } else {
                    "请先选择变量"
                },
            ) {
                move_by = 1;
            }
            if move_button(
                ui,
                selected.is_some_and(|index| index > 0 && index < count),
                icons::ARROW_UP,
                "上移所选变量",
                if has_selection {
                    "已是第一个变量"
                } else {
                    "请先选择变量"
                },
            ) {
                move_by = -1;
            }
        });
    });
    let mut edited = false;
    if add {
        let index = crate::project_edit::add_variable(inputs, outputs, state.show_outputs);
        if state.show_outputs {
            state.output_selected = Some(index);
        } else {
            state.input_selected = Some(index);
        }
        edited = true;
    }
    let (variables, selected, key) = if state.show_outputs {
        (outputs, &mut state.output_selected, "outputs")
    } else {
        (inputs, &mut state.input_selected, "inputs")
    };
    if selected.is_some_and(|index| index >= variables.len()) {
        *selected = None;
    }
    if remove {
        if let Some(index) = *selected {
            if let Some(next) = crate::project_edit::remove_variable(variables, index) {
                *selected = Some(next);
                edited = true;
            }
        }
    }
    if move_by != 0 {
        if let Some(index) = *selected {
            let next = (index as isize + move_by) as usize;
            crate::project_edit::move_variable(variables, index, next);
            *selected = Some(next);
            edited = true;
        }
    }
    ui.push_id(key, |ui| {
        edited |= table(ui, variables, selected);
    });
    edited
}

// Keep the two trailing widths stable when the window grows. The name takes the rest.
const DEFAULT_WIDTHS: [f32; 2] = [136., 96.];
const MIN_WIDTHS: [f32; 3] = [120., 104., 72.];

fn column_widths(ui: &Ui, key: egui::Id, width: f32) -> [f32; 3] {
    let [kind, dimension] = DEFAULT_WIDTHS;
    super::columns::widths(
        ui,
        key,
        [width - kind - dimension, kind, dimension],
        MIN_WIDTHS,
    )
}

fn table(ui: &mut Ui, variables: &mut [Variable], selected: &mut Option<usize>) -> bool {
    let mut edited = false;
    let width = (ui.available_width() - ui.spacing().scroll.allocated_width()).max(400.);
    let key = ui.make_persistent_id("variable-column-widths");
    let widths = column_widths(ui, key, width);
    let columns = table::Columns::new(widths);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        let (mut header, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::ROW_HEIGHT),
            egui::Sense::hover(),
        );
        let list = egui::ScrollArea::both()
            .id_salt("variables-table")
            .max_height(320.)
            .auto_shrink([false, true])
            .show_rows(ui, theme::ROW_HEIGHT, variables.len(), |ui, visible| {
                ui.set_min_width(columns.width());
                for index in visible {
                    ui.push_id(index, |ui| {
                        let variable = &mut variables[index];
                        let row = table::selectable_row(ui, *selected == Some(index));
                        row.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Row,
                                row.enabled(),
                                *selected == Some(index),
                                &variable.name,
                            )
                        });
                        let cells = columns.cells(row.rect).collect::<Vec<_>>();
                        let name = table::editor(ui, cells[0], 0, |ui| {
                            ui.add_sized(
                                ui.available_size(),
                                egui::TextEdit::singleline(&mut variable.name)
                                    .hint_text("变量名称"),
                            )
                        })
                        .inner;
                        edited |= name.changed();
                        let name = name.on_hover_text(&variable.name);
                        let kind = table::editor(ui, cells[1], 1, |ui| {
                            ComboBox::from_id_salt("type")
                                .selected_text(variable.data_type.label())
                                .width(ui.available_width())
                                .truncate()
                                .show_ui(ui, |ui| {
                                    for kind in VariableType::ALL {
                                        edited |= ui
                                            .selectable_value(
                                                &mut variable.data_type,
                                                kind,
                                                kind.label(),
                                            )
                                            .changed();
                                    }
                                })
                                .response
                        })
                        .inner;
                        let dimension = table::editor(ui, cells[2], 2, |ui| {
                            ui.add(
                                egui::DragValue::new(&mut variable.dimension)
                                    .speed(1.)
                                    .suffix(egui::Atom::grow())
                                    .min_size(ui.available_size()),
                            )
                        })
                        .inner;
                        edited |= dimension.changed();
                        if row.clicked()
                            || name.has_focus()
                            || name.clicked()
                            || kind.clicked()
                            || dimension.has_focus()
                            || dimension.clicked()
                        {
                            *selected = Some(index);
                        }
                    });
                }
            });
        header.max.x = list.inner_rect.right();
        let scroll = list.state.unclamped_offset().x;
        columns.header_left(ui, header, ["名称", "类型", "维度"], scroll);
        super::columns::resize(
            ui,
            key,
            header,
            scroll,
            widths,
            MIN_WIDTHS,
            &["名称与类型", "类型与维度"],
        );
    });
    edited
}
