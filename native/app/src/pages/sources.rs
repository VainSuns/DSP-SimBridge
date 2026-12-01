use super::{PageRequest, PageResponse, PageState, fields};
use crate::model::*;
use egui::{ComboBox, Ui};
use simbridge_ui::{icons, widgets};

pub fn show(ui: &mut Ui, project: &mut Project, state: &mut PageState, out: &mut PageResponse) {
    if project.algorithms.is_empty() {
        ui.weak("尚无算法");
        if ui
            .add(widgets::icon_button(icons::FUNCTION, "添加算法"))
            .clicked()
        {
            out.requests.push(PageRequest::AddAlgorithm);
        }
        return;
    }
    if !project
        .algorithms
        .iter()
        .any(|algorithm| Some(algorithm.id) == state.source_algorithm)
    {
        state.source_algorithm = project.algorithms.first().map(|algorithm| algorithm.id);
    }
    fields::form(ui, |ui| {
        fields::section(ui, "源码来源");
        fields::pair(ui, |ui, column| {
            if column == 0 {
                fields::row(ui, "算法", |ui| {
                    let name = project
                        .algorithms
                        .iter()
                        .find(|algorithm| Some(algorithm.id) == state.source_algorithm)
                        .map(|algorithm| algorithm.name.as_str())
                        .unwrap_or("未选择");
                    ComboBox::from_id_salt("source-algorithm")
                        .selected_text(name)
                        .width(ui.available_width())
                        .truncate()
                        .show_ui(ui, |ui| {
                            for algorithm in &project.algorithms {
                                ui.selectable_value(
                                    &mut state.source_algorithm,
                                    Some(algorithm.id),
                                    &algorithm.name,
                                );
                            }
                        });
                });
            } else if let Some(algorithm) = project
                .algorithms
                .iter_mut()
                .find(|algorithm| Some(algorithm.id) == state.source_algorithm)
            {
                ui.push_id(algorithm.id, |ui| mode(ui, algorithm, state, out));
            }
        });
        let Some(algorithm) = project
            .algorithms
            .iter_mut()
            .find(|algorithm| Some(algorithm.id) == state.source_algorithm)
        else {
            return;
        };
        ui.push_id(algorithm.id, |ui| {
            if algorithm.source_mode != SourceMode::GeneratedExample {
                let (edited, browse) = fields::path(
                    ui,
                    "源码文件",
                    "source_path",
                    &mut algorithm.source_path,
                    state,
                );
                out.edited |= edited;
                if browse {
                    out.requests.push(PageRequest::BrowseSource(algorithm.id));
                }
            }
        });
    });
}

fn mode(ui: &mut Ui, algorithm: &mut Algorithm, state: &mut PageState, out: &mut PageResponse) {
    fields::row(ui, "源码方式", |ui| {
        let mut selected = algorithm.source_mode;
        let response = ComboBox::from_id_salt("source-mode")
            .selected_text(algorithm.source_mode.label())
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for mode in SourceMode::ALL {
                    out.edited |= ui
                        .selectable_value(&mut selected, mode, mode.label())
                        .changed();
                }
            })
            .response;
        let focus_key = if algorithm.source_mode == SourceMode::GeneratedExample
            && state.focus_field == Some("source_path")
        {
            "source_path"
        } else {
            "source_mode"
        };
        fields::focus(&response, focus_key, state);
        crate::project_edit::set_source_mode(algorithm, selected);
    });
}
