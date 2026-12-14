use super::{PageRequest, PageResponse, PageState, fields};
use crate::model::*;
use egui::Ui;
use simbridge_ui::widgets;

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
        fields::section(ui, "基本信息");
        fields::pair(ui, |ui, column| {
            if column == 0 {
                out.edited |= fields::text(ui, "名称", "name", &mut target.name, state);
            } else {
                fields::readonly(ui, "芯片型号", target.kind.label());
            }
        });
        ui.add_space(12.);
        fields::section(ui, "编译配置");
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
                    fields::row(ui, "CPU 主频 (MHz)", |ui| {
                        let response = ui.add(egui::DragValue::new(&mut config.cpu_mhz));
                        fields::focus(&response, "cpu_mhz", state);
                        out.edited |= response.changed();
                    });
                }
            });
            ui.add_space(12.);
            fields::section(ui, "DDR3");
            fields::pair(ui, |ui, column| {
                if column == 0 {
                    fields::row(ui, "起始地址", |ui| {
                        let response = ui.add(
                            egui::DragValue::new(&mut config.ddr3_base)
                                .hexadecimal(8, false, true)
                                .prefix("0x")
                                .speed(16 * 1024 * 1024),
                        );
                        fields::focus(&response, "ddr3_base", state);
                        out.edited |= response.changed();
                    });
                } else {
                    fields::row(ui, "容量 (MiB)", |ui| {
                        let response = ui.add(egui::DragValue::new(&mut config.ddr3_size_mib));
                        fields::focus(&response, "ddr3_size_mib", state);
                        out.edited |= response.changed();
                    });
                }
            });
        }
        if target.kind == TargetKind::C6655 {
            ui.add_space(12.);
            fields::section(ui, "CCS 工程");
            fields::row(ui, "工程生成", |ui| {
                out.edited |= ui
                    .checkbox(&mut target.ccs.enabled, "生成 CCS 工程文件")
                    .changed();
                ui.weak("智能托管")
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
                            egui::ComboBox::from_id_salt(("env", id))
                                .width(ui.available_width())
                                .truncate()
                                .selected_text(
                                    environments
                                        .iter()
                                        .find(|e| e.id == target.ccs.environment)
                                        .map(|e| e.label.as_str())
                                        .unwrap_or(if target.ccs.environment.is_empty() {
                                            "自动匹配"
                                        } else {
                                            "需重新关联"
                                        }),
                                )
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
                                });
                        });
                    }
                });
            });
        }
        ui.add_space(12.);
        fields::section(ui, "外设");
        if target.peripherals.is_empty() {
            ui.weak("尚无外设");
            return;
        }
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            widgets::list_header(ui, &[("名称", 2.), ("接口", 1.)]);
            for peripheral in &target.peripherals {
                let row = ui
                    .push_id(peripheral.id, |ui| {
                        widgets::list_row(
                            ui,
                            false,
                            &[(&peripheral.name, 2.), (peripheral.settings.label(), 1.)],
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
