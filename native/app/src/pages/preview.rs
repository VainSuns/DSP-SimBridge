use super::PageState;
use crate::{
    model::Project,
    output::{Action, Candidate, CommitReport, Outcome, Preview, PreviewFile},
};
use egui::{
    Align, ComboBox, CursorIcon, Frame, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke,
    Ui, UiBuilder, vec2,
};
use simbridge_ui::{table, theme, widgets};
use std::path::Path;

pub fn show(
    ui: &mut Ui,
    project: &Project,
    state: &mut PageState,
    preview: Option<&mut Preview>,
    report: Option<&CommitReport>,
    stale: bool,
) {
    let Some(preview) = preview else {
        ui.weak("尚无生成预览");
        return;
    };
    let content_only = preview.is_content_only();
    if !content_only {
        ui.add_enabled_ui(!stale, |ui| {
            if !preview.adoption().is_empty() {
                let paths = preview
                    .adoption()
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.checkbox(preview.approve_adoption(), "接管已有输出目录")
                    .on_hover_text(paths);
            }
            for folder in preview.retired().to_vec() {
                let mut clean = !preview.retained(&folder);
                if ui
                    .checkbox(&mut clean, format!("清理已删除板卡 {}", folder.display()))
                    .changed()
                {
                    preview.retain(folder, !clean);
                }
            }
            if !preview.unknown().is_empty() {
                ui.collapsing(
                    format!("另有 {} 个未管理文件可能参与编译", preview.unknown().len()),
                    |ui| {
                        ScrollArea::vertical().max_height(108.).show(ui, |ui| {
                            for path in preview.unknown() {
                                ui.label(path.display().to_string());
                            }
                        });
                    },
                );
            }
        });
    }
    let retained: Vec<_> = preview
        .files
        .iter()
        .map(|f| preview.retained(&f.candidate.path))
        .collect();
    let (bounds, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let (files, content, divider) = split(ui, bounds, content_only);
    pane(ui, "preview-files", files, |ui| {
        file_table(
            ui,
            project,
            state,
            &mut preview.files,
            stale,
            content_only,
            &retained,
        );
    });
    pane(ui, "preview-content", content, |ui| {
        detail(ui, project, state, preview, report);
    });
    let wide = bounds.width() >= 760.;
    let position = ui.interact(
        divider,
        ui.scope_id().with(("preview-divider", wide)),
        Sense::click_and_drag(),
    );
    let axis = if wide { 0 } else { 1 };
    let cursor = if wide {
        CursorIcon::ResizeHorizontal
    } else {
        CursorIcon::ResizeVertical
    };
    let position = position.on_hover_and_drag_cursor(cursor);
    position.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Splitter, position.enabled(), "调整预览分栏")
    });
    if position.clicked() {
        position.request_focus();
    }
    let resized = if (position.dragged() || position.drag_stopped())
        && let Some(pointer) = position.interact_pointer_pos()
    {
        Some(pointer[axis] - bounds.min[axis] - divider.size()[axis] * 0.5)
    } else if position.has_focus() {
        let (less, more) = if wide {
            (egui::Key::ArrowLeft, egui::Key::ArrowRight)
        } else {
            (egui::Key::ArrowUp, egui::Key::ArrowDown)
        };
        let step = ui.input_mut(|input| {
            let less = input.consume_key(egui::Modifiers::NONE, less);
            let more = input.consume_key(egui::Modifiers::NONE, more);
            if less {
                -24.
            } else if more {
                24.
            } else {
                0.
            }
        });
        (step != 0.).then(|| files.size()[axis] + step)
    } else {
        None
    };
    if let Some(size) = resized {
        ui.data_mut(|data| data.insert_temp(position.id, size));
        ui.ctx().request_repaint();
    }
    let stroke = if position.dragged() || position.hovered() || position.has_focus() {
        Stroke::new(2., theme::ACCENT)
    } else {
        Stroke::new(1., theme::DIVIDER)
    };
    if wide {
        ui.painter()
            .vline(divider.center().x, divider.y_range(), stroke);
    } else {
        ui.painter()
            .hline(divider.x_range(), divider.center().y, stroke);
    }
}

fn split(ui: &Ui, bounds: Rect, content_only: bool) -> (Rect, Rect, Rect) {
    const HANDLE: f32 = 12.;
    let wide = bounds.width() >= 760.;
    let (axis, default, min_size, min_content) = if wide {
        (0, if content_only { 352. } else { 408. }, 250., 342.)
    } else {
        (1, bounds.height() * 0.4, 112., 150.)
    };
    let id = ui.scope_id().with(("preview-divider", wide));
    let size = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(default);
    let max_size = bounds.size()[axis] - min_content - HANDLE;
    let mut files = bounds;
    files.max[axis] = bounds.min[axis] + size.clamp(min_size, max_size.max(min_size));
    let mut content = bounds;
    content.min[axis] = files.max[axis] + HANDLE;
    let divider = if wide {
        Rect::from_min_max(
            Pos2::new(files.right(), bounds.top()),
            Pos2::new(content.left(), bounds.bottom()),
        )
    } else {
        Rect::from_min_max(
            Pos2::new(bounds.left(), files.bottom()),
            Pos2::new(bounds.right(), content.top()),
        )
    };
    (files, content, divider)
}

fn pane(ui: &mut Ui, id: &'static str, bounds: Rect, body: impl FnOnce(&mut Ui)) {
    let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(bounds));
    child.set_clip_rect(ui.clip_rect().intersect(bounds));
    body(&mut child);
}

fn file_table(
    ui: &mut Ui,
    project: &Project,
    state: &mut PageState,
    files: &mut [PreviewFile],
    stale: bool,
    content_only: bool,
    retained: &[bool],
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("文件 · {}", files.len())).font(theme::section_font()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if stale {
                ui.colored_label(theme::WARNING, "预览已失效");
            } else if !content_only {
                ui.weak("待写入");
            }
        });
    });
    let action_width = if content_only { 0. } else { 82. };
    let owner_width = 84.;
    let width = ui.available_width() - ui.spacing().scroll.allocated_width();
    let path_width = (width - owner_width - action_width).max(54.);
    let titles: &[&str] = if content_only {
        &["路径", "归属"]
    } else {
        &["路径", "归属", "处理"]
    };
    let columns = table::Columns::new(
        [path_width, owner_width, action_width]
            .into_iter()
            .take(titles.len()),
    );
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        let (header, _) = ui.allocate_exact_size(vec2(width, theme::ROW_HEIGHT), Sense::hover());
        columns.header_left(ui, header, titles.iter().copied(), 0.);
        ScrollArea::vertical()
            .id_salt("preview-files")
            .auto_shrink([false, false])
            .show_rows(ui, theme::ROW_HEIGHT, files.len(), |ui, visible| {
                // Use the same width even when the scrollbar appears after a resize.
                ui.set_width(width);
                for index in visible {
                    ui.push_id(index, |ui| {
                        let file = &mut files[index];
                        let (path, owner) = file_label(project, &file.candidate, content_only);
                        let path = path.to_string_lossy();
                        let selected = state.preview_selected == index;
                        let row = table::selectable_row(ui, selected);
                        row.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Row,
                                row.enabled(),
                                selected,
                                format!("{path} · {owner}"),
                            )
                        });
                        if row.clicked() {
                            state.preview_selected = index;
                            state.preview_result = false;
                        }
                        let mut cells = columns.cells(row.rect);
                        if let Some(cell) = cells.next() {
                            table::text_cell_left(ui, cell, RichText::new(path.as_ref()))
                                .on_hover_text(file.candidate.path.display().to_string());
                        }
                        if let Some(cell) = cells.next() {
                            table::text_cell_left(
                                ui,
                                cell,
                                RichText::new(owner).color(theme::MUTED),
                            )
                            .on_hover_text(owner);
                        }
                        if let Some(cell) = cells.next() {
                            if retained[index] {
                                table::text_cell_left(ui, cell, RichText::new("保留"));
                            } else if !file.choices.is_empty() && !stale {
                                let action = table::editor(ui, cell, 2, |ui| {
                                    ComboBox::from_id_salt("file-action")
                                        .selected_text(file.action.label())
                                        .width(ui.available_width())
                                        .show_ui(ui, |ui| {
                                            for &choice in &file.choices {
                                                let label = if choice == Action::Replace {
                                                    "归档并替换"
                                                } else {
                                                    choice.label()
                                                };
                                                ui.selectable_value(
                                                    &mut file.action,
                                                    choice,
                                                    label,
                                                );
                                            }
                                        })
                                        .response
                                });
                                if action.inner.clicked() {
                                    state.preview_selected = index;
                                    state.preview_result = false;
                                }
                            } else {
                                table::text_cell_left(ui, cell, RichText::new(file.action.label()));
                            }
                        }
                    });
                }
            });
    });
}

fn detail(
    ui: &mut Ui,
    project: &Project,
    state: &mut PageState,
    preview: &Preview,
    report: Option<&CommitReport>,
) {
    if let Some(report) = report {
        ui.horizontal(|ui| {
            if widgets::tab(ui, !state.preview_result, "文件内容").clicked() {
                state.preview_result = false;
            }
            if widgets::tab(ui, state.preview_result, "生成结果").clicked() {
                state.preview_result = true;
            }
        });
        if state.preview_result {
            show_report(ui, report);
            return;
        }
    }
    let Some(file) = preview.files.get(
        state
            .preview_selected
            .min(preview.files.len().saturating_sub(1)),
    ) else {
        return;
    };
    let (path, owner) = file_label(project, &file.candidate, preview.is_content_only());
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    if !file.note.is_empty() && !preview.retained(&file.candidate.path) {
        ui.colored_label(theme::WARNING, &file.note);
    }
    ui.add(egui::Label::new(RichText::new(name).font(theme::section_font())).truncate())
        .on_hover_text(file.candidate.path.display().to_string());
    ui.add(
        egui::Label::new(
            RichText::new(format!("{owner} / {}", path.display())).color(theme::MUTED),
        )
        .truncate(),
    )
    .on_hover_text(file.candidate.path.display().to_string());
    Frame::NONE
        .fill(theme::TOOLBAR)
        .stroke(egui::Stroke::new(1., theme::DIVIDER))
        .corner_radius(4)
        .inner_margin(10)
        .show(ui, |ui| {
            ScrollArea::both()
                .id_salt(("candidate-content", &file.candidate.path))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(String::from_utf8_lossy(&file.candidate.bytes))
                                .monospace(),
                        )
                        .wrap_mode(egui::TextWrapMode::Extend)
                        .selectable(true),
                    );
                });
        });
}

fn show_report(ui: &mut Ui, report: &CommitReport) {
    ui.label(if report.success {
        "生成完成"
    } else {
        "生成未完成"
    });
    ScrollArea::both()
        .id_salt("generation-results")
        .show(ui, |ui| {
            for file in &report.files {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        if file.outcome == Outcome::Failed {
                            theme::ERROR
                        } else {
                            theme::MUTED
                        },
                        file.outcome.label(),
                    );
                    ui.label(file.path.display().to_string());
                });
                if !file.message.is_empty() {
                    ui.colored_label(
                        if file.outcome == Outcome::Failed {
                            theme::ERROR
                        } else {
                            theme::MUTED
                        },
                        &file.message,
                    );
                }
            }
        });
}

fn file_label<'a>(
    project: &'a Project,
    file: &'a Candidate,
    content_only: bool,
) -> (&'a Path, &'a str) {
    let dsp_root = if content_only {
        "DSP"
    } else {
        &project.dsp_output
    };
    let sfun_root = if content_only {
        "S-Function"
    } else {
        &project.sfun_output
    };
    if !dsp_root.is_empty()
        && let Ok(path) = file.path.strip_prefix(dsp_root)
    {
        let mut parts = path.components();
        if let Some(target) = parts
            .next()
            .and_then(|part| part.as_os_str().to_str())
            .and_then(|name| name.strip_prefix("target_"))
            .and_then(|id| id.parse().ok())
            .and_then(|id| project.target(id))
        {
            return (parts.as_path(), &target.name);
        }
        return (path, "DSP");
    }
    if !sfun_root.is_empty()
        && let Ok(path) = file.path.strip_prefix(sfun_root)
    {
        if let Some(algorithm) = file.algorithm_id.and_then(|id| project.algorithm(id)) {
            let path = path.strip_prefix(&algorithm.generated_name).unwrap_or(path);
            return (path, &algorithm.name);
        }
        return (path, "S-Function");
    }
    (&file.path, "文件")
}
