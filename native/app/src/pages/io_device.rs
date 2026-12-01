use super::{PageRequest, PageResponse, PageState, fields};
use crate::model::*;
use egui::{ComboBox, Ui};
use simbridge_ui::theme;

pub fn show(
    ui: &mut Ui,
    project: &mut Project,
    id: Id,
    state: &mut PageState,
    out: &mut PageResponse,
) {
    let Some(device) = project.io_devices.iter_mut().find(|device| device.id == id) else {
        return;
    };
    fields::form(ui, |ui| {
        editor(ui, device, id, &project.targets, state, out)
    });
}

fn editor(
    ui: &mut Ui,
    device: &mut IoDevice,
    id: Id,
    targets: &[Target],
    state: &mut PageState,
    out: &mut PageResponse,
) {
    let target = targets
        .iter()
        .find(|target| Some(target.id) == device.target_id);
    let peripheral = target.and_then(|target| {
        target
            .peripherals
            .iter()
            .find(|item| Some(item.id) == device.peripheral_id)
    });
    fields::section(ui, "基本信息");
    fields::pair(ui, |ui, column| {
        if column == 0 {
            out.edited |= fields::text(ui, "设备名称", "name", &mut device.name, state);
        } else {
            channel(ui, &mut device.channel, out);
        }
    });
    ui.add_space(12.);
    fields::section(ui, "板卡与外设");
    fields::pair(ui, |ui, column| {
        if column == 0 {
            fields::row(ui, "板卡", |ui| {
                let mut selected = device.target_id;
                let width =
                    (ui.available_width() - if target.is_some() { 40. } else { 0. }).max(0.);
                ui.allocate_ui_with_layout(
                    egui::vec2(width, theme::ROW_HEIGHT),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let response = ComboBox::from_id_salt("target")
                            .selected_text(
                                target
                                    .map(|target| target.name.as_str())
                                    .unwrap_or("未选择"),
                            )
                            .width(ui.available_width())
                            .truncate()
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut selected, None, "未选择");
                                for target in targets {
                                    ui.selectable_value(
                                        &mut selected,
                                        Some(target.id),
                                        &target.name,
                                    );
                                }
                            })
                            .response;
                        fields::focus(&response, "binding", state);
                    },
                );
                if selected != device.target_id {
                    out.requests.push(PageRequest::ConfigureIoDevice {
                        device: id,
                        target: selected,
                        peripheral: None,
                    });
                }
                if let Some(target) = target {
                    if ui.link("定位").clicked() {
                        out.requests
                            .push(PageRequest::Select(Selection::Target(target.id)));
                    }
                }
            });
        } else {
            fields::row(ui, "外设", |ui| {
                let mut selected = device.peripheral_id;
                let width =
                    (ui.available_width() - if peripheral.is_some() { 40. } else { 0. }).max(0.);
                ui.allocate_ui_with_layout(
                    egui::vec2(width, theme::ROW_HEIGHT),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ComboBox::from_id_salt("peripheral")
                            .selected_text(
                                peripheral
                                    .map(|item| item.name.as_str())
                                    .unwrap_or("未选择"),
                            )
                            .width(ui.available_width())
                            .truncate()
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut selected, None, "未选择");
                                if let Some(target) = target {
                                    for item in &target.peripherals {
                                        ui.selectable_value(
                                            &mut selected,
                                            Some(item.id),
                                            &item.name,
                                        );
                                    }
                                }
                            });
                    },
                );
                if selected != device.peripheral_id {
                    out.requests.push(PageRequest::ConfigureIoDevice {
                        device: id,
                        target: device.target_id,
                        peripheral: selected,
                    });
                }
                if let (Some(target), Some(peripheral)) = (target, peripheral) {
                    if ui.link("定位").clicked() {
                        out.requests
                            .push(PageRequest::Select(Selection::Peripheral {
                                target: target.id,
                                peripheral: peripheral.id,
                            }));
                    }
                }
            });
        }
    });
    let (port, socket) = match &mut device.channel {
        Channel::W5300Tcp { socket, port } | Channel::W5300Udp { socket, port } => {
            (port, Some(socket))
        }
        Channel::NdkUdp { port } => (port, None),
        _ => return,
    };
    ui.add_space(12.);
    fields::section(ui, "端口参数");
    let mut socket = socket;
    fields::pair(ui, |ui, column| {
        if column == 0 {
            fields::row(ui, "端口", |ui| {
                let width = ui.available_width();
                let response = ui.add(
                    egui::DragValue::new(port)
                        .speed(1.)
                        .min_size(egui::vec2(width, theme::ROW_HEIGHT)),
                );
                fields::focus(&response, "port", state);
                out.edited |= response.changed();
            });
        } else if let Some(socket) = socket.as_deref_mut() {
            fields::row(ui, "Socket", |ui| {
                let response = ComboBox::from_id_salt("socket")
                    .selected_text(socket.to_string())
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for value in 0..crate::devices::W5300_SOCKET_COUNT {
                            out.edited |= ui
                                .selectable_value(socket, value, value.to_string())
                                .changed();
                        }
                    })
                    .response;
                fields::focus(&response, "socket", state);
            });
        }
    });
}

fn channel(ui: &mut Ui, channel: &mut Channel, out: &mut PageResponse) {
    if let Channel::W5300Tcp { socket, port } | Channel::W5300Udp { socket, port } = *channel {
        fields::row(ui, "通信方式", |ui| {
            ComboBox::from_id_salt("channel")
                .selected_text(channel.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    out.edited |= ui
                        .selectable_value(channel, Channel::W5300Tcp { socket, port }, "TCP")
                        .changed();
                    out.edited |= ui
                        .selectable_value(channel, Channel::W5300Udp { socket, port }, "UDP")
                        .changed();
                });
        });
    } else {
        fields::readonly(ui, "通信方式", channel.label());
    }
}
