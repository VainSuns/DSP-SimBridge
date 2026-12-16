mod list;

use super::{PageRequest, PageResponse, PageState, fields};
use crate::{model::*, sources::builtins};
use egui::{ComboBox, Ui};
use simbridge_ui::{icons, theme, widgets};

pub fn show(ui: &mut Ui, project: &mut Project, state: &mut PageState, out: &mut PageResponse) {
    if project.algorithms.is_empty() {
        fields::icon_heading(ui, icons::FUNCTION, "尚无算法");
        ui.weak("添加算法后，可在这里配置各算法的源码。");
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
                catalog: &builtins::ALGORITHM,
                source: &a.source,
            })
            .collect::<Vec<_>>();
        list::show(
            ui,
            "算法",
            &rows,
            &mut state.source_algorithm,
            state.focus_field.is_some(),
        );
        if let Some(a) = project
            .algorithms
            .iter_mut()
            .find(|a| Some(a.id) == state.source_algorithm)
        {
            fields::icon_heading(ui, icons::FUNCTION, &a.name);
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
            .map(|t| list::Row {
                id: t.id,
                name: &t.name,
                catalog: builtins::board(t.kind),
                source: &t.board_source,
            })
            .collect::<Vec<_>>();
        if rows.is_empty() {
            fields::icon_heading(ui, icons::CIRCUIT_BOARD, "尚无板卡");
            ui.weak("在项目树中添加板卡后，可在这里配置板级源码。");
            return;
        }
        list::show(
            ui,
            "板卡",
            &rows,
            &mut state.source_target,
            state.focus_field.is_some(),
        );
        if let Some(t) = project
            .targets
            .iter_mut()
            .find(|t| Some(t.id) == state.source_target)
        {
            fields::icon_heading(ui, icons::CIRCUIT_BOARD, &t.name);
            if t.kind == TargetKind::F28377D {
                ui.weak(
                    "CPU1 RAM · 板级源码须实现 void Board_Init(void)，默认使用 20 MHz 外部晶振。",
                );
            }
            editor(
                ui,
                &mut t.board_source,
                builtins::board(t.kind),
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
                .truncate()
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
                let label = current.map_or("请重新选择", |item| item.label);
                let response = ComboBox::from_id_salt("source_builtin")
                    .selected_text(label)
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
                    .response
                    .on_hover_text(label);
                fields::focus(&response, "source_builtin", state);
            });
            if catalog.find(source.builtin.as_deref()).is_none() {
                ui.colored_label(theme::WARNING, "原内置实现不可用，请重新选择。");
            } else {
                ui.weak("更新已有实现时，请在生成预览的写入清单中选择「归档并替换」。");
            }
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
            ui.weak("生成时复制源文件，原文件保持不变。");
        } else if source.mode == SourceMode::ExternalReference {
            fields::row(ui, "原引用文件", |ui| {
                ui.add(egui::Label::new(egui::RichText::new(&source.path).weak()).truncate())
                    .on_hover_text(&source.path);
            });
            ui.colored_label(
                theme::WARNING,
                "请重新选择源码方式。选择「外部源码」可沿用原路径。",
            );
        } else {
            ui.weak("生成接口和适配文件后，请自行将实现文件加入工程。");
        }
    });
}
