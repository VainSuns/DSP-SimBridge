use super::{PageRequest, PageResponse, PageState, fields};
use crate::model::{CustomFile, InitFunction, Project, Target, TargetKind};
use crate::sources::init;
use egui::{ComboBox, RichText, TextEdit, Ui};
use simbridge_ui::{icons, table, theme, widgets};
use std::{
    path::Path,
    sync::{Arc, OnceLock},
};

type Choices = Arc<OnceLock<Result<Vec<InitFunction>, String>>>;

fn init_selector(ui: &mut Ui, file: &mut CustomFile) -> bool {
    let key = ui.make_persistent_id(("init-choices", &file.source_path));
    let label = file
        .init
        .as_ref()
        .map(InitFunction::signature)
        .unwrap_or_else(|| "不调用".into());
    let combo = ComboBox::from_id_salt("init")
        .selected_text(&label)
        .width(ui.available_width())
        .truncate()
        .show_ui(ui, |ui| {
            let mut changed = ui
                .selectable_value(&mut file.init, None, "不调用")
                .changed();
            // Read once per opening, including after edits in an external editor.
            let choices = ui
                .data_mut(|data| data.get_temp::<Choices>(key))
                .unwrap_or_else(|| {
                    let choices = Choices::default();
                    let result = choices.clone();
                    let path = file.source_path.clone();
                    let ctx = ui.ctx().clone();
                    if let Err(e) = std::thread::Builder::new().spawn(move || {
                        let _ = result.set(init::read(&path));
                        ctx.request_repaint();
                    }) {
                        let _ = choices.set(Err(e.to_string()));
                    }
                    ui.data_mut(|data| data.insert_temp(key, choices.clone()));
                    choices
                });
            match choices.get() {
                None => {
                    ui.weak("正在读取…");
                }
                Some(Err(e)) => {
                    ui.colored_label(theme::ERROR, e);
                }
                Some(Ok(list)) if list.is_empty() => {
                    ui.weak("未找到可调用的无参函数");
                }
                Some(Ok(list)) => {
                    for f in list {
                        changed |= ui
                            .selectable_value(&mut file.init, Some(f.clone()), f.signature())
                            .changed();
                    }
                }
            }
            changed
        });
    combo.response.on_hover_text(label);
    if combo.inner.is_none() {
        ui.data_mut(|data| data.remove::<Choices>(key));
    }
    combo.inner.unwrap_or(false)
}

fn action(ui: &mut Ui, icon: &str, label: &str, enabled: bool) -> bool {
    let color = (icon == icons::DELETE).then_some(theme::ERROR);
    let response = ui
        .add_enabled(
            enabled,
            egui::Button::new(icons::centered_glyph(icon, 16., color)),
        )
        .on_hover_text(label)
        .on_disabled_hover_text(if !enabled && icon == icons::ARROW_UP {
            "已是第一个文件"
        } else if !enabled && icon == icons::ARROW_DOWN {
            "已是最后一个文件"
        } else {
            label
        });
    widgets::label_icon(&response, label);
    response.clicked()
}

pub fn show(ui: &mut Ui, project: &mut Project, state: &mut PageState, out: &mut PageResponse) {
    fields::form(ui, |ui| {
        let Some(board) = target(ui, project, state) else {
            return;
        };
        ui.add_space(12.);
        let count = board.custom_files.len();
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("文件 · {count}")).font(theme::section_font()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(widgets::icon_button(icons::FILE_PLUS, "添加文件"))
                    .clicked()
                {
                    out.requests.push(PageRequest::AddCustom(board.id));
                }
            });
        });
        let custom = board.kind == TargetKind::C6655;
        if custom {
            ui.weak("板级初始化后、BIOS_start 前按列表顺序调用。int 返回非零时停止启动。");
        }
        if count == 0 {
            ui.add_space(4.);
            ui.weak("此板卡尚无自定义文件。可一次添加多个 .c 和 .h 文件。");
            return;
        }
        egui::ScrollArea::horizontal().show(ui, |ui| {
            let key = ui.make_persistent_id(("custom-columns", custom));
            let operations = if custom { 96. } else { 48. };
            let minimum = [88., 100., 108., if custom { 120. } else { 0. }];
            let width = ui
                .available_width()
                .max(minimum.iter().sum::<f32>() + operations);
            ui.set_width(width);
            let defaults = if custom {
                [
                    width * 0.17,
                    width * 0.37 - operations,
                    width * 0.20,
                    width * 0.26,
                ]
            } else {
                [width * 0.23, width * 0.50 - operations, width * 0.27, 0.]
            };
            let widths = super::columns::widths(ui, key, defaults, minimum);
            let titles: &[&str] = if custom {
                &["文件名", "源文件路径", "目标目录", "初始化函数", "操作"]
            } else {
                &["文件名", "源文件路径", "目标目录", "操作"]
            };
            let columns = table::Columns::new(
                widths
                    .into_iter()
                    .take(titles.len() - 1)
                    .chain([operations]),
            );
            let mut reorder = None;
            let mut remove = None;
            ui.spacing_mut().item_spacing.y = 0.;
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(width, theme::ROW_HEIGHT), egui::Sense::hover());
            columns.header_left(ui, rect, titles.iter().copied(), 0.);
            super::columns::resize(
                ui,
                key,
                rect,
                0.,
                widths,
                minimum,
                &["文件名与路径", "路径与目标目录", "目标目录与初始化函数"][..titles.len() - 2],
            );

            // Reuse the page's vertical scroll area. Keep editors alive during focus changes.
            let (start, end) = if state.focus_field == Some("custom_files")
                || ui.memory(|m| m.focused().is_some())
            {
                (0, count)
            } else {
                let top = ui.cursor().top();
                let clip = ui.clip_rect();
                let start = ((clip.top() - top) / theme::ROW_HEIGHT).floor() as usize;
                let end = ((clip.bottom() - top) / theme::ROW_HEIGHT).ceil() as usize;
                (start.min(count), end.max(start).min(count))
            };
            ui.add_space(start as f32 * theme::ROW_HEIGHT);
            ui.skip_ahead_auto_ids(start);
            for (offset, file) in board.custom_files[start..end].iter_mut().enumerate() {
                let index = start + offset;
                ui.push_id((board.id, index), |ui| {
                    let row = table::selectable_row(ui, false);
                    let cells: Vec<_> = columns.cells(row.rect).collect();
                    let name = Path::new(&file.source_path)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    table::text_cell_left(ui, cells[0], RichText::new(name))
                        .on_hover_text(&file.source_path);
                    table::text_cell_left(
                        ui,
                        cells[1],
                        RichText::new(&file.source_path).color(theme::MUTED),
                    )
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
                            edit.on_hover_text(if file.directory == "." {
                                "根目录"
                            } else {
                                file.directory.as_str()
                            });
                            widgets::icon_menu(
                                ui,
                                icons::CHEVRON_DOWN,
                                "选择目标目录",
                                |ui| {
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
                                },
                            );
                        })
                        .response
                    });
                    if custom {
                        if init::is_c(&file.source_path) {
                            out.edited |=
                                table::editor(ui, cells[3], 3, |ui| init_selector(ui, file)).inner;
                        } else {
                            table::text_cell_left(ui, cells[3], RichText::new("—").weak());
                        }
                    }
                    let col = cells.len() - 1;
                    table::editor(ui, cells[col], col, |ui| {
                        ui.spacing_mut().item_spacing.x = 2.;
                        ui.add_space(if custom { 2. } else { 8. });
                        if custom {
                            if action(ui, icons::ARROW_UP, "上移文件", index > 0) {
                                reorder = Some((index, index - 1));
                            }
                            if action(ui, icons::ARROW_DOWN, "下移文件", index + 1 < count) {
                                reorder = Some((index, index + 1));
                            }
                            ui.add_space(6.);
                        }
                        if action(ui, icons::DELETE, "移除文件", true) {
                            remove = Some(index);
                        }
                    });
                });
            }
            ui.add_space((count - end) as f32 * theme::ROW_HEIGHT);
            if let Some(index) = remove {
                board.custom_files.remove(index);
                out.edited = true;
            } else if let Some((from, to)) = reorder {
                board.custom_files.swap(from, to);
                out.edited = true;
            }
        });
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
        fields::icon_heading(ui, icons::CIRCUIT_BOARD, "尚无板卡");
        ui.weak("在项目树中添加板卡后，可为它添加自定义文件。");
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
            })
            .response
            .on_hover_text(&current.name);
    });
    project
        .targets
        .iter_mut()
        .find(|t| Some(t.id) == state.source_target)
}
