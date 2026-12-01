use super::{PageResponse, PageState, fields};
use crate::model::*;
use egui::Ui;

pub fn show(ui: &mut Ui, project: &mut Project, state: &mut PageState, out: &mut PageResponse) {
    fields::form(ui, |ui| {
        fields::section(ui, "基本信息");
        fields::pair(ui, |ui, column| {
            if column == 0 {
                out.edited |= fields::text(ui, "项目名称", "name", &mut project.name, state);
            }
        });
        ui.add_space(12.);
        fields::section(ui, "项目概况");
        ui.horizontal(|ui| {
            ui.label(format!("{} 块板卡", project.targets.len()));
            ui.separator();
            ui.label(format!("{} 个 IoDevice", project.io_devices.len()));
            ui.separator();
            ui.label(format!("{} 个算法", project.algorithms.len()));
        });
        if let Ok(words @ 1..) = crate::interface::project_buffer_words(project) {
            ui.collapsing("生成资源", |ui| {
                fields::readonly(ui, "通信缓冲", &format!("{words} 个 16 位字"));
            });
        }
    });
}
