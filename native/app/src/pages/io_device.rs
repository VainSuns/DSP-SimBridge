use super::{PageRequest, PageResponse, PageState, fields};
use crate::model::*;
use egui::{ComboBox, Ui};
use simbridge_ui::{icons, theme};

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

fn binding<'a>(
    ui: &mut Ui,
    key: &'static str,
    selected: &mut Option<Id>,
    name: Option<&str>,
    options: impl Iterator<Item = (Id, &'a str)>,
) -> (egui::Response, bool) {
    // Reserve the location link even when the binding is empty.
    let width = (ui.available_width() - ui.spacing().item_spacing.x - 36.).max(48.);
    let label = name.unwrap_or("未选择");
    let response = ui
        .allocate_ui_with_layout(
            egui::vec2(width, theme::ROW_HEIGHT),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ComboBox::from_id_salt(key)
                    .selected_text(label)
                    .width(ui.available_width())
                    .truncate()
                    .show_ui(ui, |ui| {
                        ui.selectable_value(selected, None, "未选择");
                        for (id, option) in options {
                            ui.selectable_value(selected, Some(id), option);
                        }
                    })
                    .response
                    .on_hover_text(label)
            },
        )
        .inner;
    let locate = name.is_some_and(|name| {
        ui.link("定位")
            .on_hover_text(format!("打开「{name}」的配置"))
            .clicked()
    });
    (response, locate)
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
    fields::icon_heading(ui, icons::PLUG, "基本信息");
    fields::pair(ui, |ui, column| {
        if column == 0 {
            out.edited |= fields::text(ui, "设备名称", "name", &mut device.name, state);
        } else {
            channel(ui, &mut device.channel, out);
        }
    });
    ui.add_space(12.);
    fields::icon_heading(ui, icons::CIRCUIT_BOARD, "板卡与外设");
    fields::pair(ui, |ui, column| {
        if column == 0 {
            fields::row(ui, "板卡", |ui| {
                let mut selected = device.target_id;
                let (response, locate) = binding(
                    ui,
                    "target",
                    &mut selected,
                    target.map(|t| t.name.as_str()),
                    targets.iter().map(|t| (t.id, t.name.as_str())),
                );
                fields::focus(&response, "binding", state);
                if selected != device.target_id {
                    out.requests.push(PageRequest::ConfigureIoDevice {
                        device: id,
                        target: selected,
                        peripheral: None,
                    });
                }
                if locate && let Some(target) = target {
                    out.requests
                        .push(PageRequest::Select(Selection::Target(target.id)));
                }
            });
        } else {
            fields::row(ui, "外设", |ui| {
                let mut selected = device.peripheral_id;
                let (_, locate) = binding(
                    ui,
                    "peripheral",
                    &mut selected,
                    peripheral.map(|p| p.name.as_str()),
                    target
                        .into_iter()
                        .flat_map(|t| &t.peripherals)
                        .map(|p| (p.id, p.name.as_str())),
                );
                if selected != device.peripheral_id {
                    out.requests.push(PageRequest::ConfigureIoDevice {
                        device: id,
                        target: device.target_id,
                        peripheral: selected,
                    });
                }
                if locate && let (Some(target), Some(peripheral)) = (target, peripheral) {
                    out.requests
                        .push(PageRequest::Select(Selection::Peripheral {
                            target: target.id,
                            peripheral: peripheral.id,
                        }));
                }
            });
        }
    });
    match target {
        None if targets.is_empty() => {
            ui.weak("请先在项目树中添加板卡。");
        }
        None => {
            ui.weak("先选择板卡，再选择该板卡上的外设。");
        }
        Some(t) if t.peripherals.is_empty() => {
            ui.weak("此板卡尚无外设。点击板卡旁的「定位」可前往添加。");
        }
        Some(_) if peripheral.is_none() => {
            ui.weak("请选择外设以配置通信方式。");
        }
        _ => {}
    }
    let (port, socket) = match &mut device.channel {
        Channel::W5300Tcp { socket, port } | Channel::W5300Udp { socket, port } => {
            (port, Some(socket))
        }
        Channel::NdkUdp { port } => (port, None),
        _ => return,
    };
    ui.add_space(12.);
    fields::icon_heading(ui, icons::ETHERNET, "端口参数");
    let mut socket = socket;
    fields::pair(ui, |ui, column| {
        if column == 0 {
            out.edited |= fields::numeric(
                ui,
                "端口",
                "port",
                egui::DragValue::new(port).speed(1.),
                state,
            );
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
