use super::{PageRequest, PageResponse, PageState, fields};
use crate::model::*;
use egui::Ui;
use simbridge_ui::{icons, table, theme, widgets};

fn peripheral_header(ui: &mut Ui, board: Id) -> [f32; 2] {
    const DEFAULT: f32 = 2. / 3.;
    let key = ui.make_persistent_id(("peripheral-columns", board));
    let width = ui.available_width().max(1.);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(width, theme::ROW_HEIGHT), egui::Sense::hover());
    let min = 80_f32.min(width * 0.5);
    let ratio = ui.data(|data| data.get_temp::<f32>(key)).unwrap_or(DEFAULT);
    let mut left = (width * ratio).clamp(min, width - min);
    let handle = egui::Rect::from_center_size(
        egui::pos2(rect.left() + left, rect.center().y),
        egui::vec2(10., rect.height()),
    );
    let divider = ui
        .interact(handle, key, egui::Sense::click_and_drag())
        .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal)
        .on_hover_text("拖动调整列宽，双击恢复默认比例");
    divider.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Splitter,
            divider.enabled(),
            "调整名称和接口列宽",
        )
    });
    if divider.double_clicked() {
        ui.data_mut(|data| data.remove::<f32>(key));
        left = (width * DEFAULT).clamp(min, width - min);
    } else if divider.dragged() {
        left = (left + divider.drag_delta().x).clamp(min, width - min);
        ui.data_mut(|data| data.insert_temp(key, left / width));
    }
    let widths = [left, width - left];
    table::Columns::new(widths).header_left(ui, rect, ["名称", "接口"], 0.);
    if divider.hovered() || divider.dragged() {
        ui.painter().vline(
            rect.left() + left,
            rect.y_range(),
            egui::Stroke::new(2., theme::ACCENT),
        );
    }
    widths
}

pub fn show(
    ui: &mut Ui,
    project: &mut Project,
    id: Id,
    state: &mut PageState,
    out: &mut PageResponse,
    environments: &[crate::ccs::Environment],
) {
    let Some(target) = project.targets.iter_mut().find(|target| target.id == id) else {
        return;
    };
    fields::form(ui, |ui| {
        fields::icon_heading(ui, icons::CIRCUIT_BOARD, "基本信息");
        fields::pair(ui, |ui, column| {
            if column == 0 {
                out.edited |= fields::text(ui, "板卡名称", "name", &mut target.name, state);
            } else {
                fields::readonly(ui, "芯片型号", target.kind.label());
            }
        });
        ui.add_space(12.);
        fields::icon_heading(ui, icons::SETTINGS, "编译配置");
        if target.kind == TargetKind::F28377D {
            fields::pair(ui, |ui, column| {
                out.edited |= if column == 0 {
                    fields::text(ui, "封装", "package", &mut target.package, state)
                } else {
                    fields::choice(
                        ui,
                        "ABI",
                        "abi",
                        &mut target.abi,
                        &["eabi", "coffabi"],
                        state,
                    )
                };
            });
        } else if let Some(config) = &mut target.c6655 {
            fields::pair(ui, |ui, column| {
                if column == 0 {
                    fields::readonly(ui, "ABI", &target.abi);
                } else {
                    out.edited |= fields::numeric(
                        ui,
                        "CPU 主频 (MHz)",
                        "cpu_mhz",
                        egui::DragValue::new(&mut config.cpu_mhz),
                        state,
                    );
                }
            });
            ui.add_space(12.);
            fields::icon_heading(ui, icons::CPU, "DDR3 内存");
            fields::pair(ui, |ui, column| {
                out.edited |= if column == 0 {
                    fields::numeric(
                        ui,
                        "起始地址",
                        "ddr3_base",
                        egui::DragValue::new(&mut config.ddr3_base)
                            .hexadecimal(8, false, true)
                            .prefix("0x")
                            .speed(16 * 1024 * 1024),
                        state,
                    )
                } else {
                    fields::numeric(
                        ui,
                        "容量 (MiB)",
                        "ddr3_size_mib",
                        egui::DragValue::new(&mut config.ddr3_size_mib),
                        state,
                    )
                };
            });
        }
        if target.kind == TargetKind::C6655 {
            ui.add_space(12.);
            fields::icon_heading(ui, icons::HAMMER, "CCS 工程");
            fields::row(ui, "工程生成", |ui| {
                out.edited |= ui
                    .checkbox(&mut target.ccs.enabled, "生成 CCS 工程文件")
                    .changed();
                ui.weak("冲突时确认")
                    .on_hover_text("保留本地修改，冲突时由你选择是否覆盖。");
            });
            ui.add_enabled_ui(target.ccs.enabled, |ui| {
                fields::pair(ui, |ui, column| {
                    if column == 0 {
                        fields::row(ui, "工程名称", |ui| {
                            out.edited |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut target.ccs.name)
                                        .hint_text("自动命名")
                                        .desired_width(f32::INFINITY),
                                )
                                .changed();
                        });
                    } else {
                        fields::row(ui, "开发环境", |ui| {
                            let current =
                                environments.iter().find(|e| e.id == target.ccs.environment);
                            let missing = current.is_none() && !target.ccs.environment.is_empty();
                            let label = current.map(|e| e.label.as_str()).unwrap_or(if missing {
                                "需重新关联"
                            } else {
                                "自动匹配"
                            });
                            let selected = if missing {
                                egui::RichText::new(label).color(theme::WARNING)
                            } else {
                                egui::RichText::new(label)
                            };
                            let response = egui::ComboBox::from_id_salt(("env", id))
                                .width(ui.available_width())
                                .truncate()
                                .selected_text(selected)
                                .show_ui(ui, |ui| {
                                    out.edited |= ui
                                        .selectable_value(
                                            &mut target.ccs.environment,
                                            String::new(),
                                            "自动匹配",
                                        )
                                        .changed();
                                    for e in environments {
                                        out.edited |= ui
                                            .selectable_value(
                                                &mut target.ccs.environment,
                                                e.id.clone(),
                                                &e.label,
                                            )
                                            .changed();
                                    }
                                })
                                .response;
                            response.on_hover_text(if missing {
                                "原开发环境不可用，请选择其他环境或自动匹配。"
                            } else {
                                label
                            });
                        });
                    }
                });
            });
        }
        ui.add_space(12.);
        fields::icon_heading(
            ui,
            icons::PLUG,
            &format!("外设 · {}", target.peripherals.len()),
        );
        if target.peripherals.is_empty() {
            ui.weak("此板卡尚无外设。点击上方「添加外设」开始配置。");
            return;
        }
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            let [name_width, interface_width] = peripheral_header(ui, id);
            for peripheral in &target.peripherals {
                let row = ui
                    .push_id(peripheral.id, |ui| {
                        widgets::list_row(
                            ui,
                            false,
                            &[
                                (&peripheral.name, name_width),
                                (peripheral.settings.label(), interface_width),
                            ],
                        )
                    })
                    .inner;
                if row.clicked() {
                    out.requests
                        .push(PageRequest::Select(Selection::Peripheral {
                            target: id,
                            peripheral: peripheral.id,
                        }));
                }
            }
        });
    });
}
