use super::{PageState, fields};
use crate::model::{Variable, VariableType};
use egui::{ComboBox, Ui};
use simbridge_ui::{icons, table, theme, widgets};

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
            ui.menu_button("更多", |ui| {
                widgets::context_menu_style(ui);
                if ui
                    .add_enabled(
                        count > 1 && selected.is_some_and(|index| index < count),
                        widgets::context_menu_button(icons::DELETE, "删除变量"),
                    )
                    .clicked()
                {
                    remove = true;
                    ui.close();
                }
            });
            add = ui
                .add(widgets::icon_button(icons::ADD, "添加变量"))
                .clicked();
            ui.add_space(4.);
            if ui
                .add_enabled(
                    selected.is_some_and(|index| index < count && index + 1 < count),
                    egui::Button::new(icons::toolbar_glyph(icons::ARROW_DOWN)),
                )
                .on_hover_text("下移所选变量")
                .on_disabled_hover_text("下移所选变量")
                .clicked()
            {
                move_by = 1;
            }
            if ui
                .add_enabled(
                    selected.is_some_and(|index| index > 0 && index < count),
                    egui::Button::new(icons::toolbar_glyph(icons::ARROW_UP)),
                )
                .on_hover_text("上移所选变量")
                .on_disabled_hover_text("上移所选变量")
                .clicked()
            {
                move_by = -1;
            }
        });
    });
    ui.separator();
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

fn table(ui: &mut Ui, variables: &mut [Variable], selected: &mut Option<usize>) -> bool {
    let mut edited = false;
    let width = (ui.available_width() - ui.spacing().scroll.allocated_width()).max(400.);
    let columns = table::Columns::new([width - 232., 136., 96.]);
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
                                egui::TextEdit::singleline(&mut variable.name),
                            )
                        })
                        .inner;
                        edited |= name.changed();
                        let kind = table::editor(ui, cells[1], 1, |ui| {
                            ComboBox::from_id_salt("type")
                                .selected_text(variable.data_type.label())
                                .width(ui.available_width())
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
                                    .min_size(egui::vec2(0., ui.available_height())),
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
        columns.header_left(
            ui,
            header,
            ["名称", "类型", "维度"],
            list.state.unclamped_offset().x,
        );
    });
    edited
}
