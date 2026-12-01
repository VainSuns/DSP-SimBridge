//! User-observable style reference; no project persistence or device operations.
use eframe::egui;
use simbridge_ui::{icons, theme, widgets};

struct Gallery {
    name: String,
    address: String,
    port: String,
    selected: usize,
    transport: &'static str,
    enabled: bool,
    dialog: bool,
}

impl Default for Gallery {
    fn default() -> Self {
        Self {
            name: "网络接口".into(),
            address: "192.168.1.100".into(),
            port: "5000".into(),
            selected: 0,
            transport: "UDP",
            enabled: true,
            dialog: false,
        }
    }
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("toolbar")
            .frame(widgets::toolbar_frame())
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("公共控件与样式");
                    ui.separator();
                    if ui
                        .add(widgets::icon_button(icons::SETTINGS, "对话框示例"))
                        .clicked()
                    {
                        self.dialog = true;
                    }
                    ui.label(egui::RichText::new("仅展示，不保存或连接设备").color(theme::MUTED));
                });
            });
        egui::Panel::bottom("status")
            .frame(widgets::status_frame())
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("示例数据 · 可编辑字段，观察选择、焦点、禁用和提示状态")
                        .color(theme::MUTED),
                );
            });
        egui::Panel::left("navigation")
            .default_size(230.)
            .resizable(true)
            .show(ui, |ui| {
                ui.strong("配置示例");
                ui.add_space(theme::GROUP_GAP);
                egui::CollapsingHeader::new("示例项目")
                    .default_open(true)
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new("板卡 A · F28377D")
                            .default_open(true)
                            .show(ui, |ui| {
                                for (index, name) in
                                    ["网络接口 · W5300", "SCI-A", "SCI-B"].iter().enumerate()
                                {
                                    if ui.selectable_label(self.selected == index, *name).clicked()
                                    {
                                        self.selected = index;
                                    }
                                }
                            });
                        egui::CollapsingHeader::new("板卡 B · C6655")
                            .default_open(true)
                            .show(ui, |ui| {
                                if ui
                                    .selectable_label(self.selected == 3, "网络接口 · UDP")
                                    .clicked()
                                {
                                    self.selected = 3;
                                }
                            });
                    });
            });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("紧凑表单");
                ui.add_space(theme::GROUP_GAP);
                egui::Grid::new("fields")
                    .num_columns(4)
                    .spacing([12., 8.])
                    .show(ui, |ui| {
                        ui.label("名称");
                        ui.text_edit_singleline(&mut self.name);
                        ui.label("通信方式");
                        egui::ComboBox::from_id_salt("transport")
                            .selected_text(self.transport)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.transport, "UDP", "UDP");
                                ui.selectable_value(&mut self.transport, "TCP", "TCP");
                            });
                        ui.end_row();
                        ui.label("IP 地址");
                        ui.text_edit_singleline(&mut self.address);
                        ui.label("端口");
                        ui.add(egui::TextEdit::singleline(&mut self.port).desired_width(90.));
                        ui.end_row();
                    });
                ui.add_space(theme::GROUP_GAP);
                ui.collapsing("更多配置", |ui| {
                    ui.checkbox(&mut self.enabled, "允许编辑示例字段");
                    ui.add_enabled(self.enabled, egui::TextEdit::singleline(&mut self.name));
                });
                ui.add_space(theme::GROUP_GAP);
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    let _ = ui.add(widgets::primary_button("主要操作"));
                    let _ = ui.button("普通操作");
                    let _ = ui.add(widgets::danger_button("删除"));
                    ui.add_enabled(false, egui::Button::new("暂不可用"))
                        .on_disabled_hover_text("对应功能尚未接入");
                    let response = ui.button("右键菜单");
                    response.context_menu(|ui| {
                        widgets::context_menu_style(ui);
                        if ui.add(widgets::icon_button(icons::COPY, "复制")).clicked() {
                            ui.close();
                        }
                        if ui
                            .add(widgets::icon_button(icons::DELETE, "删除"))
                            .clicked()
                        {
                            ui.close();
                        }
                    });
                });
                ui.add_space(theme::GROUP_GAP);
                ui.heading("紧凑表格");
                egui::Grid::new("table")
                    .striped(true)
                    .min_row_height(theme::ROW_HEIGHT)
                    .spacing([24., 4.])
                    .show(ui, |ui| {
                        for heading in ["名称", "通信方式", "端口", "状态"] {
                            ui.strong(heading);
                        }
                        ui.end_row();
                        for (name, port, status) in
                            [("电流环", "5000", "已配置"), ("电压环", "5001", "待配置")]
                        {
                            ui.label(name);
                            ui.label("UDP");
                            ui.label(port);
                            ui.label(status);
                            ui.end_row();
                        }
                    });
                ui.add_space(theme::GROUP_GAP);
                ui.heading("反馈示例");
                for (icon, color, message) in [
                    (icons::INFO, theme::ACCENT, "配置已修改，请重新预览。"),
                    (icons::WARNING, theme::WARNING, "新算法尚未选择通信接口。"),
                    (
                        icons::ERROR,
                        theme::ERROR,
                        "Socket 2 已被电流环使用，请选择其他 Socket。",
                    ),
                ] {
                    ui.horizontal(|ui| {
                        ui.add(egui::WidgetAtom::new(icons::centered_glyph(
                            icon,
                            16.,
                            Some(color),
                        )));
                        ui.label(egui::RichText::new(message).color(color));
                    });
                }
            });
        });
        if self.dialog {
            let response = egui::Modal::new(egui::Id::unique("dialog-example"))
                .frame(widgets::dialog_frame())
                .show(&ctx, |ui| {
                    ui.set_width(360.);
                    widgets::dialog_heading(ui, "删除配置？");
                    ui.label("这是对话框样式示例，不会删除任何数据。");
                    widgets::dialog_actions(ui);
                    widgets::dialog_buttons(ui, |ui| {
                        if ui.button("取消").clicked() {
                            self.dialog = false;
                        }
                        if ui.add(widgets::danger_button("删除")).clicked() {
                            self.dialog = false;
                        }
                    });
                });
            if response.should_close() {
                self.dialog = false;
            }
        }
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "DSP-SimBridge · 样式参考",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1050., 700.])
                .with_min_inner_size([800., 550.]),
            ..Default::default()
        },
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(Gallery::default()))
        }),
    )
}
