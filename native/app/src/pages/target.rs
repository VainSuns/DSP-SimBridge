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
        } else {
            fields::readonly(ui, "ABI", &target.abi);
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
