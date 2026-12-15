use super::{PageResponse, PageState, fields};
use crate::model::*;
use egui::{ComboBox, Ui};
use simbridge_ui::icons;

pub fn show(
    ui: &mut Ui,
    project: &mut Project,
    target_id: Id,
    peripheral_id: Id,
    state: &mut PageState,
    out: &mut PageResponse,
) {
    let Some(target) = project
        .targets
        .iter_mut()
        .find(|target| target.id == target_id)
    else {
        return;
    };
    let Some(peripheral) = target
        .peripherals
        .iter_mut()
        .find(|item| item.id == peripheral_id)
    else {
        return;
    };
    fields::form(ui, |ui| {
        fields::icon_heading(ui, icons::PLUG, "基本信息");
        fields::pair(ui, |ui, column| {
            if column == 0 {
                out.edited |= fields::text(ui, "外设名称", "name", &mut peripheral.name, state);
            } else {
                fields::readonly(ui, "接口", peripheral.settings.label());
            }
        });
        ui.add_space(12.);
        match &mut peripheral.settings {
            PeripheralSettings::W5300(network) => network_fields(ui, network, false, state, out),
            PeripheralSettings::Ndk(network) => network_fields(ui, network, true, state, out),
            PeripheralSettings::Sci(serial) => serial_fields(ui, serial, state, out),
        }
    });
}

fn network_fields(
    ui: &mut Ui,
    network: &mut Network,
    ndk: bool,
    state: &mut PageState,
    out: &mut PageResponse,
) {
    fields::icon_heading(ui, icons::ETHERNET, "网络参数");
    fields::pair(ui, |ui, column| {
        out.edited |= if column == 0 {
            fields::text(ui, "IP 地址", "ip", &mut network.ip, state)
        } else {
            fields::text(ui, "子网掩码", "subnet", &mut network.subnet, state)
        };
    });
    fields::pair(ui, |ui, column| {
        if column == 0 {
            out.edited |= fields::text(ui, "网关", "gateway", &mut network.gateway, state);
        } else if ndk {
            out.edited |= fields::numeric(
                ui,
                "PHY 地址",
                "phy_addr",
                egui::DragValue::new(&mut network.phy_addr)
                    .range(0..=31)
                    .clamp_existing_to_range(false),
                state,
            );
        } else {
            out.edited |= fields::text(ui, "MAC 地址", "mac", &mut network.mac, state);
        }
    });
    if ndk {
        fields::pair(ui, |ui, column| {
            if column == 0 {
                fields::row(ui, "MAC 地址来源", |ui| {
                    let response = ComboBox::from_id_salt("mac_source")
                        .selected_text(network.mac_source.label())
                        .width(ui.available_width())
                        .truncate()
                        .show_ui(ui, |ui| {
                            for source in [MacSource::Efuse, MacSource::Project, MacSource::Board] {
                                out.edited |= ui
                                    .selectable_value(
                                        &mut network.mac_source,
                                        source,
                                        source.label(),
                                    )
                                    .changed();
                            }
                        })
                        .response;
                    fields::focus(&response, "mac_source", state);
                });
            } else if network.mac_source == MacSource::Project {
                out.edited |= fields::text(ui, "MAC 地址", "mac", &mut network.mac, state);
            } else if network.mac_source == MacSource::Board {
                fields::row(ui, "板级函数", |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new("c6655_board_get_mac").weak())
                            .truncate(),
                    )
                    .on_hover_text("请在板级源码中实现 c6655_board_get_mac()。");
                });
            }
        });
    }
}

fn serial_fields(ui: &mut Ui, serial: &mut Serial, state: &mut PageState, out: &mut PageResponse) {
    fields::icon_heading(ui, icons::CABLE, "串口参数");
    fields::pair(ui, |ui, column| {
        if column == 0 {
            out.edited |= fields::choice(
                ui,
                "SCI 外设",
                "module",
                &mut serial.module,
                &crate::devices::SCI_MODULES,
                state,
            );
        } else {
            fields::row(ui, "期望波特率", |ui| {
                let response = ComboBox::from_id_salt("baud")
                    .selected_text(serial.baud.to_string())
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for baud in crate::devices::SCI_BAUDS {
                            out.edited |= ui
                                .selectable_value(&mut serial.baud, *baud, baud.to_string())
                                .changed();
                        }
                    })
                    .response;
                fields::focus(&response, "baud", state);
            });
        }
    });
    let baud = crate::devices::baud(serial.baud).ok();
    fields::pair(ui, |ui, column| {
        if column == 0 {
            fields::readonly(
                ui,
                "实际波特率",
                &baud
                    .as_ref()
                    .map(|b| format!("{:.3}", b.actual_baud))
                    .unwrap_or_else(|| "—".into()),
            );
        } else {
            fields::readonly(
                ui,
                "误差 (baud)",
                &baud
                    .as_ref()
                    .map(|b| {
                        format!(
                            "{:+.3} ({:+.3}%)",
                            b.signed_error_baud,
                            b.signed_relative_error_ratio * 100.
                        )
                    })
                    .unwrap_or_else(|| "—".into()),
            );
        }
    });
    ui.add_space(12.);
    fields::icon_heading(ui, icons::CIRCUIT_BOARD, "引脚");
    fields::pair(ui, |ui, column| {
        if column == 0 {
            out.edited |= pin_selector(
                ui,
                "RX 引脚",
                "rx_gpio",
                &mut serial.rx_gpio,
                &crate::devices::sci_pins(&serial.module, false),
                state,
            );
        } else {
            out.edited |= pin_selector(
                ui,
                "TX 引脚",
                "tx_gpio",
                &mut serial.tx_gpio,
                &crate::devices::sci_pins(&serial.module, true),
                state,
            );
        }
    });
    ui.add_space(4.);
    egui::CollapsingHeader::new("引脚电气属性")
        .open(
            matches!(
                state.focus_field,
                Some("rx_pin_type" | "tx_pin_type" | "rx_qualification")
            )
            .then_some(true),
        )
        .show(ui, |ui| {
            fields::pair(ui, |ui, column| {
                out.edited |= if column == 0 {
                    fields::choice(
                        ui,
                        "RX 引脚类型",
                        "rx_pin_type",
                        &mut serial.rx_pin_type,
                        &["Standard", "Pull-up"],
                        state,
                    )
                } else {
                    fields::choice(
                        ui,
                        "RX 采样方式",
                        "rx_qualification",
                        &mut serial.rx_qualification,
                        &["Sync", "Async"],
                        state,
                    )
                };
            });
            fields::pair(ui, |ui, column| {
                if column == 0 {
                    out.edited |= fields::choice(
                        ui,
                        "TX 引脚类型",
                        "tx_pin_type",
                        &mut serial.tx_pin_type,
                        &["Standard", "Pull-up"],
                        state,
                    );
                }
            });
        });
    egui::CollapsingHeader::new("收发方向控制")
        .open(
            matches!(
                state.focus_field,
                Some("ctrl_gpio" | "ctrl_pin_type" | "ctrl_level")
            )
            .then_some(true),
        )
        .show(ui, |ui| {
            let enabled = serial.ctrl_gpio != "None" && !serial.ctrl_gpio.is_empty();
            fields::pair(ui, |ui, column| {
                if column == 0 {
                    out.edited |= pin_selector(
                        ui,
                        "控制引脚",
                        "ctrl_gpio",
                        &mut serial.ctrl_gpio,
                        &crate::devices::control_pins(),
                        state,
                    );
                } else {
                    ui.add_enabled_ui(enabled, |ui| {
                        out.edited |= fields::choice(
                            ui,
                            "引脚类型",
                            "ctrl_pin_type",
                            &mut serial.ctrl_pin_type,
                            &["Standard", "Pull-up"],
                            state,
                        );
                    })
                    .response
                    .on_disabled_hover_text("请先选择控制引脚");
                }
            });
            fields::pair(ui, |ui, column| {
                if column == 0 {
                    ui.add_enabled_ui(enabled, |ui| {
                        out.edited |= fields::choice(
                            ui,
                            "发送有效电平",
                            "ctrl_level",
                            &mut serial.ctrl_tx_active_level,
                            &["High", "Low"],
                            state,
                        );
                    })
                    .response
                    .on_disabled_hover_text("请先选择控制引脚");
                }
            });
        });
}

fn pin_selector(
    ui: &mut Ui,
    label: &str,
    key: &'static str,
    value: &mut String,
    options: &[String],
    state: &mut PageState,
) -> bool {
    fields::row(ui, label, |ui| {
        let mut changed = false;
        let response = ComboBox::from_id_salt(key)
            .selected_text(if value.is_empty() {
                "未选择"
            } else if value == "None" {
                "无"
            } else {
                value.as_str()
            })
            .width(ui.available_width())
            .truncate()
            .show_ui(ui, |ui| {
                changed |= ui
                    .selectable_value(value, String::new(), "未选择")
                    .changed();
                if key == "ctrl_gpio" {
                    changed |= ui.selectable_value(value, "None".into(), "无").changed();
                }
                for option in options {
                    changed |= ui.selectable_value(value, option.clone(), option).changed();
                }
            })
            .response;
        fields::focus(&response, key, state);
        if !value.is_empty() && value != "None" {
            response.on_hover_text(value.as_str());
        }
        changed
    })
}
