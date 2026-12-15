mod list;

use super::{PageRequest, PageResponse, PageState, fields};
use crate::{model::*, sources::builtins};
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
    fields::form(ui, |ui| {
        let rows = project
            .algorithms
            .iter()
            .map(|a| list::Row {
                id: a.id,
                name: &a.name,
                source: &a.source,
            })
            .collect::<Vec<_>>();
        list::show(
            ui,
            "算法",
            &rows,
            &builtins::ALGORITHM,
            &mut state.source_algorithm,
            state.focus_field.is_some(),
        );
        if let Some(a) = project
            .algorithms
            .iter_mut()
            .find(|a| Some(a.id) == state.source_algorithm)
        {
            fields::section(ui, &a.name);
            editor(
                ui,
                &mut a.source,
                &builtins::ALGORITHM,
                PageRequest::BrowseSource(a.id),
                state,
                out,
            );
        }
    });
}

pub fn board(ui: &mut Ui, project: &mut Project, state: &mut PageState, out: &mut PageResponse) {
    fields::form(ui, |ui| {
        let rows = project
            .targets
            .iter()
            .filter(|t| t.kind == TargetKind::C6655)
            .map(|t| list::Row {
                id: t.id,
                name: &t.name,
                source: &t.board_source,
            })
            .collect::<Vec<_>>();
        if rows.is_empty() {
            ui.weak("尚无 C6655 板卡");
            return;
        }
        list::show(
            ui,
            "板卡",
            &rows,
            &builtins::C6655_BOARD,
            &mut state.source_target,
            state.focus_field.is_some(),
        );
        if let Some(t) = project
            .targets
            .iter_mut()
            .find(|t| Some(t.id) == state.source_target)
        {
            fields::section(ui, &t.name);
            editor(
                ui,
                &mut t.board_source,
                &builtins::C6655_BOARD,
                PageRequest::BrowseBoard(t.id),
                state,
                out,
            );
        }
    });
}

fn editor(
    ui: &mut Ui,
    source: &mut SourceConfig,
    catalog: &builtins::Catalog,
    request: PageRequest,
    state: &mut PageState,
    out: &mut PageResponse,
) {
    ui.push_id(format!("{request:?}"), |ui| {
        fields::row(ui, "源码方式", |ui| {
            let mut mode = source.mode;
            let response = ComboBox::from_id_salt("source-mode")
                .selected_text(mode.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for option in SourceMode::ALL {
                        ui.selectable_value(&mut mode, option, option.label());
                    }
                })
                .response;
            if mode != source.mode {
                source.select(mode);
                out.edited = true;
            }
            let key = if source.mode != SourceMode::ExternalCopy
                && state.focus_field == Some("source_path")
            {
                "source_path"
            } else {
                "source_mode"
            };
            fields::focus(&response, key, state);
        });
        if source.mode == SourceMode::GeneratedExample {
            fields::row(ui, "内置实现", |ui| {
                let current = catalog.find(source.builtin.as_deref());
                let response = ComboBox::from_id_salt("source_builtin")
                    .selected_text(current.map_or("请重新选择", |item| item.label))
                    .width(ui.available_width())
                    .truncate()
                    .show_ui(ui, |ui| {
                        for option in catalog.options() {
                            let selected = current.is_some_and(|item| item.id == option.id);
                            if ui.selectable_label(selected, option.label).clicked() && !selected {
                                source.builtin = Some(option.id.into());
                                out.edited = true;
                            }
                        }
                    })
                    .response;
                fields::focus(&response, "source_builtin", state);
            });
        } else if source.mode == SourceMode::ExternalCopy {
            let (edited, browse) = fields::path(
                ui,
                "源码文件",
                "source_path",
                "输入或选择 .c 源文件路径",
                &mut source.path,
                state,
            );
            out.edited |= edited;
            if browse {
                out.requests.push(request);
            }
        } else if source.mode == SourceMode::ExternalReference {
            fields::readonly(ui, "原引用文件", &source.path);
        }
    });
}
