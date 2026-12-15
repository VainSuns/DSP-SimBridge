use super::{PageRequest, PageResponse, PageState, fields};
use crate::model::{Project, Target, TargetKind};
use egui::{ComboBox, RichText, TextEdit, Ui};
use simbridge_ui::{icons, table, theme, widgets};
use std::path::Path;

pub fn show(ui: &mut Ui, project: &mut Project, state: &mut PageState, out: &mut PageResponse) {
    fields::form(ui, |ui| {
        let Some(board) = target(ui, project, state) else {
            return;
        };
        ui.add_space(12.);
        ui.horizontal(|ui| {
            fields::section(ui, "文件");
            if ui
                .add(widgets::icon_button(icons::ADD, "添加文件"))
                .clicked()
            {
                out.requests.push(PageRequest::AddCustom(board.id));
            }
        });
        let width = ui.available_width();
        let dir = (width * 0.27).max(116.);
        let name = (width * 0.23).max(90.);
        let columns = table::Columns::new([name, (width - name - dir - 40.).max(48.), dir, 40.]);
        let mut remove = None;
        ui.spacing_mut().item_spacing.y = 0.;
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(width, theme::ROW_HEIGHT), egui::Sense::hover());
        columns.header_left(
            ui,
            rect,
            ["文件名", "源文件路径", "目标目录", ""].into_iter(),
            0.,
        );
        for (index, file) in board.custom_files.iter_mut().enumerate() {
            ui.push_id((board.id, index), |ui| {
                let row = table::selectable_row(ui, false);
                let cells: Vec<_> = columns.cells(row.rect).collect();
                let name = Path::new(&file.source_path)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                table::text_cell_left(ui, cells[0], RichText::new(name))
                    .on_hover_text(&file.source_path);
                table::text_cell_left(ui, cells[1], RichText::new(&file.source_path))
                    .on_hover_text(&file.source_path);
                table::editor(ui, cells[2], 2, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.;
                        let edit = ui.add(
                            TextEdit::singleline(&mut file.directory)
                                .desired_width((ui.available_width() - 30.).max(45.)),
                        );
                        fields::focus(&edit, "custom_files", state);
                        out.edited |= edit.changed();
                        widgets::icon_menu(ui, icons::CHEVRON_DOWN, "选择目标目录", |ui| {
                            for dir in ["custom", "platform", "project", "."]
                                .into_iter()
                                .chain((board.kind == TargetKind::C6655).then_some("board"))
                            {
                                if ui
                                    .selectable_label(
                                        file.directory == dir,
                                        if dir == "." { "根目录" } else { dir },
                                    )
                                    .clicked()
                                {
                                    out.edited |= file.directory != dir;
                                    file.directory = dir.into();
                                    ui.close();
                                }
                            }
                        });
                    })
                    .response
                });
                let delete = table::editor(ui, cells[3], 3, |ui| {
                    ui.button(icons::toolbar_glyph(icons::DELETE))
                        .on_hover_text("移除文件")
                        .on_disabled_hover_text("移除文件")
                })
                .inner;
                if delete.clicked() {
                    remove = Some(index);
                }
            });
        }
        if let Some(index) = remove {
            board.custom_files.remove(index);
            out.edited = true;
        }
    });
}

fn target<'a>(
    ui: &mut Ui,
    project: &'a mut Project,
    state: &mut PageState,
) -> Option<&'a mut Target> {
    let Some(current) = state
        .source_target
        .and_then(|id| project.target(id))
        .or_else(|| project.targets.first())
    else {
        ui.weak("尚无板卡");
        return None;
    };
    state.source_target = Some(current.id);
    fields::row(ui, "板卡", |ui| {
        ComboBox::from_id_salt("source-owner")
            .selected_text(&current.name)
            .width(ui.available_width())
            .truncate()
            .show_ui(ui, |ui| {
                for board in &project.targets {
                    ui.selectable_value(&mut state.source_target, Some(board.id), &board.name);
                }
            });
    });
    project
        .targets
        .iter_mut()
        .find(|t| Some(t.id) == state.source_target)
}
