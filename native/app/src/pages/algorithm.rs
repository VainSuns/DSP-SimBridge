use super::{PageRequest, PageResponse, PageState, fields, io};
use crate::model::*;
use egui::{ComboBox, Grid, Ui};
use simbridge_ui::theme;

pub fn show(
    ui: &mut Ui,
    project: &mut Project,
    id: Id,
    state: &mut PageState,
    out: &mut PageResponse,
) {
    let choices = project.io_device_choices();
    let Some(algorithm) = project
        .algorithms
        .iter_mut()
        .find(|algorithm| algorithm.id == id)
    else {
        return;
    };
    fields::form(ui, |ui| {
        ui.label(egui::RichText::new("基本信息").font(theme::section_font()));
        ui.add_space(8.);
        ui.spacing_mut().item_spacing = egui::vec2(24., 8.);
        fields::pair(ui, |ui, column| {
            ui.spacing_mut().item_spacing.x = 8.;
            out.edited |= match column {
                0 => fields::text(ui, "显示名称", "name", &mut algorithm.name, state),
                _ => fields::text(
                    ui,
                    "生成名称",
                    "generated_name",
                    &mut algorithm.generated_name,
                    state,
                ),
            };
        });
        fields::pair(ui, |ui, column| {
            ui.spacing_mut().item_spacing.x = 8.;
            if column == 0 {
                fields::row(ui, "采样周期 (s)", |ui| {
                    let width = ui.available_width();
                    let response = ui.add_sized(
                        [width, theme::ROW_HEIGHT],
                        egui::DragValue::new(&mut algorithm.sample_time)
                            .speed(0.00001)
                            .min_size(egui::vec2(width, theme::ROW_HEIGHT))
                            .custom_formatter(|value, _| format!("{value:e}")),
                    );
                    fields::focus(&response, "sample_time", state);
                    out.edited |= response.changed();
                });
            } else {
                device_reference(ui, algorithm, &choices, state, out);
            }
        });
        ui.add_space(4.);
        egui::CollapsingHeader::new("通信限制")
            .open((state.focus_field == Some("payload_limit")).then_some(true))
            .show(ui, |ui| {
                fields::row(ui, "最大载荷 (B)", |ui| {
                    let response = ui
                        .add(egui::DragValue::new(&mut algorithm.payload_limit).speed(2.))
                        .on_hover_text("协议安全上限，单位为 8 位字节；不是缓冲区分配大小。");
                    fields::focus(&response, "payload_limit", state);
                    out.edited |= response.changed();
                });
            });
    });
    ui.add_space(18.);
    out.edited |= io::show(ui, &mut algorithm.inputs, &mut algorithm.outputs, state);
    ui.add_space(12.);
    ui.collapsing("接口摘要", |ui| {
        interface_summary(ui, algorithm);
    });
}

fn interface_summary(ui: &mut Ui, algorithm: &Algorithm) {
    let Ok(report) = crate::interface::report(algorithm) else {
        ui.weak("请完善输入、输出变量。");
        return;
    };
    let columns = [
        [
            ("输入消息 (B)", report.input_payload_octets.to_string()),
            ("输入数据 (B)", report.input_data_octets.to_string()),
            ("接收帧 (16-bit 字)", report.rx_frame_words.to_string()),
            (
                "协议缓冲 (16-bit 字)",
                report.protocol_buffer_words.to_string(),
            ),
        ],
        [
            ("输出消息 (B)", report.output_payload_octets.to_string()),
            ("输出数据 (B)", report.output_data_octets.to_string()),
            ("发送帧 (16-bit 字)", report.tx_frame_words.to_string()),
            ("接口标识", format!("{:08X}", report.hash)),
        ],
    ];
    fields::form(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 24.;
        fields::pair(ui, |ui, column| {
            Grid::new(("interface-summary", column))
                .spacing([20., 6.])
                .show(ui, |ui| {
                    for (label, value) in &columns[column] {
                        ui.weak(*label);
                        ui.label(value);
                        ui.end_row();
                    }
                });
        });
    });
}

fn device_reference(
    ui: &mut Ui,
    algorithm: &Algorithm,
    choices: &[(Id, String)],
    state: &mut PageState,
    out: &mut PageResponse,
) {
    fields::row(ui, "IoDevice", |ui| {
        let mut selected = algorithm.io_device_id;
        let width = (ui.available_width() - 56.).max(60.);
        ui.scope(|ui| {
            let response = ComboBox::from_id_salt("io-device-reference")
                .selected_text(
                    choices
                        .iter()
                        .find(|(id, _)| Some(*id) == selected)
                        .map(|(_, name)| name.as_str())
                        .unwrap_or("未选择"),
                )
                .width(width)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut selected, None, "未选择");
                    for (id, name) in choices {
                        ui.selectable_value(&mut selected, Some(*id), name);
                    }
                })
                .response;
            fields::focus(&response, "binding", state);
        })
        .response;
        if selected != algorithm.io_device_id {
            out.requests.push(PageRequest::SelectIoDevice {
                algorithm: algorithm.id,
                device: selected,
            });
        }
        if ui
            .add_enabled(algorithm.io_device_id.is_some(), egui::Link::new("定位"))
            .on_hover_text("打开所选 IoDevice")
            .clicked()
        {
            if let Some(id) = algorithm.io_device_id {
                out.requests
                    .push(PageRequest::Select(Selection::IoDevice(id)));
            }
        }
    });
}
