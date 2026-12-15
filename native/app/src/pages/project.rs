use super::{PageResponse, PageState, fields};
use crate::model::*;
use egui::Ui;
use simbridge_ui::{icons, theme};

pub fn show(ui: &mut Ui, project: &mut Project, state: &mut PageState, out: &mut PageResponse) {
    fields::form(ui, |ui| {
        fields::section(ui, "基本信息");
        out.edited |= fields::text(ui, "项目名称", "name", &mut project.name, state);

        ui.add_space(12.);
        fields::section(ui, "项目概况");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 24.;
            for (icon, count, label) in [
                (icons::CIRCUIT_BOARD, project.targets.len(), "块板卡"),
                (icons::PLUG, project.io_devices.len(), "个 IoDevice"),
                (icons::FUNCTION, project.algorithms.len(), "个算法"),
            ] {
                ui.add(
                    egui::WidgetAtom::new((
                        icons::centered_glyph(icon, 16., Some(theme::ACCENT)),
                        format!("{count} {label}"),
                    ))
                    .gap(theme::GROUP_GAP)
                    .min_size(egui::vec2(0., theme::ROW_HEIGHT))
                    .wrap_mode(egui::TextWrapMode::Extend),
                );
            }
        });

        if let Ok(words @ 1..) = crate::interface::project_buffer_words(project) {
            ui.add_space(12.);
            fields::section(ui, "生成资源");
            fields::readonly(ui, "通信缓冲", &format!("{words} 个 16 位字"));
        }
    });
}
