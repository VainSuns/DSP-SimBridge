use super::{PageState, fields};
use crate::{
    chrome::WriteTone,
    model::Project,
    output::{Action, Candidate, CommitReport, Outcome, Preview},
};
use egui::{
    Align, ComboBox, CursorIcon, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, Ui,
    UiBuilder, vec2,
};
use simbridge_ui::{code_viewer, icons, table, theme, widgets};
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
        fields::icon_heading(ui, icons::FILE_SEARCH, "尚无生成预览");
        ui.weak("点击上方「生成预览」查看文件内容。预览无需设置输出目录。");
        return;
    };
    let content_only = preview.is_content_only();
    if !content_only
        && (!preview.adoption().is_empty()
            || !preview.retired().is_empty()
            || !preview.unknown().is_empty())
    {
        ScrollArea::vertical()
            .id_salt("preview-notices")
            .max_height((ui.available_height() * 0.3).max(48.))
            .show(ui, |ui| {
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
                            RichText::new(format!(
                                "另有 {} 个未管理文件可能参与编译",
                                preview.unknown().len()
                            ))
                            .color(theme::WARNING),
                            |ui| {
                                for path in preview.unknown() {
                                    ui.add(egui::Label::new(path.display().to_string()).wrap());
                                }
                            },
                        );
                    }
                });
            });
    }
    let (bounds, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let (files, content, divider) = split(ui, bounds, content_only);
    pane(ui, "preview-files", files, |ui| {
        file_table(ui, project, state, preview, stale, report);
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
    let position = position
        .on_hover_and_drag_cursor(cursor)
        .on_hover_text("拖动调整分栏，双击恢复默认大小。选中后可用方向键微调。");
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
    if position.double_clicked() {
        ui.data_mut(|data| data.remove::<f32>(position.id));
        ui.ctx().request_repaint();
    } else if let Some(size) = resized {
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
    let (axis, default, min_size, min_content): (usize, f32, f32, f32) = if wide {
        (
            0,
            if content_only { 368. } else { 464. },
            if content_only { 250. } else { 316. },
            342.,
        )
    } else {
        (1, bounds.height() * 0.4, 112., 150.)
    };
    let id = ui.scope_id().with(("preview-divider", wide));
    let size = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(default);
    let space = (bounds.size()[axis] - HANDLE).max(0.);
    let max_size = (space - min_content).max(space * 0.4);
    let mut files = bounds;
    files.max[axis] = bounds.min[axis] + size.clamp(min_size.min(max_size), max_size);
    let mut content = bounds;
    content.min[axis] = (files.max[axis] + HANDLE).min(bounds.max[axis]);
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

fn action_text(action: Action, choices: &[Action]) -> RichText {
    let label = if !choices.is_empty() && action == Action::Replace {
        "归档并替换"
    } else {
        action.label()
    };
    RichText::new(label).color(match WriteTone::for_action(action, choices) {
        WriteTone::Warning => theme::WARNING,
        WriteTone::Danger => theme::ERROR,
        _ if action == Action::Decide => theme::WARNING,
        _ if matches!(action, Action::Create | Action::Migrate) => theme::ACCENT,
        _ => theme::MUTED,
    })
}

fn file_table(
    ui: &mut Ui,
    project: &Project,
    state: &mut PageState,
    preview: &mut Preview,
    stale: bool,
    report: Option<&CommitReport>,
) {
    let content_only = preview.is_content_only();
    let cleanup = preview.cleanup();
    let pending = preview
        .files
        .iter()
        .filter(|file| file.action == Action::Decide && !preview.retained(&file.candidate.path))
        .count();
    let count = preview.files.len();
    ui.horizontal(|ui| {
        ui.add(egui::WidgetAtom::new(icons::centered_glyph(
            icons::FOLDER,
            16.,
            Some(theme::ACCENT),
        )));
        ui.label(RichText::new(format!("文件 · {count}")).font(theme::section_font()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if state.edited_since_preview {
                ui.colored_label(theme::WARNING, "已编辑，请重新预览")
                    .on_hover_text("当前显示的是编辑前的预览。");
            } else if let Some(report) = report {
                let operation = if cleanup { "清理" } else { "生成" };
                let (color, status) = if report.success {
                    (theme::MUTED, "完成")
                } else {
                    (theme::ERROR, "未完成")
                };
                ui.colored_label(color, format!("上次{operation}{status}"))
                    .on_hover_text("显示上次执行时的预览。请重新预览以检查当前配置和文件。");
            } else if stale {
                ui.colored_label(theme::WARNING, "请重新预览");
            } else if pending > 0 {
                ui.colored_label(theme::WARNING, format!("待确认 · {pending}"));
            } else if cleanup {
                ui.weak("待清理");
            } else if !content_only {
                ui.weak("待写入");
            } else {
                ui.weak("内容预览");
            }
        });
    });
    let key = ui.make_persistent_id(("preview-columns", content_only));
    let minimum = [104., 68., if content_only { 0. } else { 92. }];
    let width =
        (ui.available_width() - ui.spacing().scroll.bar_width - 4.).max(minimum.iter().sum());
    let action = if content_only { 0. } else { 116. };
    let widths = super::columns::widths(ui, key, [width - 96. - action, 96., action], minimum);
    let titles: &[&str] = if content_only {
        &["路径", "归属"]
    } else {
        &["路径", "归属", "处理"]
    };
    let columns = table::Columns::new(widths.into_iter().take(titles.len()));
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        let (header, _) = ui.allocate_exact_size(vec2(width, theme::ROW_HEIGHT), Sense::hover());
        columns.header_left(ui, header, titles.iter().copied(), 0.);
        super::columns::resize(
            ui,
            key,
            header,
            0.,
            widths,
            minimum,
            &["路径与归属", "归属与处理"][..titles.len() - 1],
        );
        ScrollArea::vertical()
            .id_salt("preview-files")
            .auto_shrink([false, false])
            .show_rows(ui, theme::ROW_HEIGHT, count, |ui, visible| {
                // Use the same width even when the scrollbar appears after a resize.
                ui.set_width(width);
                for index in visible {
                    ui.push_id(index, |ui| {
                        let retained = preview.retained(&preview.files[index].candidate.path);
                        let file = &mut preview.files[index];
                        let (path, owner) = file_label(project, &file.candidate, content_only);
                        let relative = path.to_string_lossy();
                        let selected = state.preview_selected == index;
                        let row = table::selectable_row(ui, selected);
                        row.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Row,
                                row.enabled(),
                                selected,
                                format!("{relative} · {owner}"),
                            )
                        });
                        if row.clicked() {
                            state.preview_selected = index;
                            state.preview_result = false;
                        }
                        let mut cells = columns.cells(row.rect);
                        if let Some(cell) = cells.next() {
                            let full_width = ui
                                .painter()
                                .layout_no_wrap(
                                    relative.to_string(),
                                    egui::TextStyle::Body.resolve(ui.style()),
                                    theme::TEXT,
                                )
                                .size()
                                .x;
                            let label = if full_width > cell.width() - 12.
                                && path.components().count() > 1
                                && let Some(name) = path.file_name()
                            {
                                format!("…/{}", name.to_string_lossy())
                            } else {
                                relative.into_owned()
                            };
                            table::text_cell_left(
                                ui,
                                cell,
                                RichText::new(label).color(if selected {
                                    theme::ACCENT
                                } else {
                                    theme::TEXT
                                }),
                            )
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
                            if retained {
                                table::text_cell_left(ui, cell, action_text(Action::Keep, &[]))
                                    .on_hover_text("保留已删除板卡的输出目录");
                            } else if !file.choices.is_empty() && !stale {
                                let action = table::editor(ui, cell, 2, |ui| {
                                    ComboBox::from_id_salt("file-action")
                                        .selected_text(action_text(file.action, &file.choices))
                                        .width(ui.available_width())
                                        .truncate()
                                        .show_ui(ui, |ui| {
                                            for &choice in &file.choices {
                                                ui.selectable_value(
                                                    &mut file.action,
                                                    choice,
                                                    action_text(choice, &file.choices),
                                                );
                                            }
                                        })
                                        .response
                                });
                                if action.inner.clicked() {
                                    state.preview_selected = index;
                                    state.preview_result = false;
                                }
                                action.inner.on_hover_ui(|ui| {
                                    ui.label(action_text(file.action, &file.choices));
                                    if !file.note.is_empty() {
                                        ui.label(&file.note);
                                    }
                                });
                            } else {
                                let response = table::text_cell_left(
                                    ui,
                                    cell,
                                    action_text(file.action, &file.choices),
                                );
                                if !file.note.is_empty() {
                                    response.on_hover_text(&file.note);
                                }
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
            if widgets::icon_tab(ui, !state.preview_result, icons::FILE_CODE, "候选内容").clicked()
            {
                state.preview_result = false;
            }
            if widgets::icon_tab(
                ui,
                state.preview_result,
                if report.success {
                    icons::CHECK
                } else {
                    icons::ERROR
                },
                if preview.cleanup() {
                    "清理结果"
                } else {
                    "生成结果"
                },
            )
            .clicked()
            {
                state.preview_result = true;
            }
        });
        if state.preview_result {
            show_report(ui, report, preview.cleanup());
            return;
        }
    }
    let index = state
        .preview_selected
        .min(preview.files.len().saturating_sub(1));
    let Some(file) = preview.files.get(index) else {
        return;
    };
    let (path, owner) = file_label(project, &file.candidate, preview.is_content_only());
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    fields::icon_heading(ui, icons::FILE_CODE, &name);
    ui.add(
        egui::Label::new(
            RichText::new(format!("{owner} / {}", path.display())).color(theme::MUTED),
        )
        .truncate(),
    )
    .on_hover_text(file.candidate.path.display().to_string());
    if let Some(report) = report {
        // The report starts with one result per candidate in preview order.
        if let Some(result) = report
            .files
            .get(index)
            .filter(|r| r.path == file.candidate.path)
        {
            ui.colored_label(
                outcome_color(&result.outcome),
                format!("{} · 下方为执行前的候选内容", result.outcome.label()),
            )
            .on_hover_text("未从磁盘重新读取文件，实际内容可能不同。");
        } else {
            ui.weak("下方为执行前的候选内容，实际文件可能不同。");
        }
    } else if !preview.is_content_only() {
        let retained = preview.retained(&file.candidate.path);
        let action = if retained { Action::Keep } else { file.action };
        ui.horizontal(|ui| {
            ui.label(action_text(action, &file.choices));
            if !retained && !file.note.is_empty() {
                ui.add(
                    egui::Label::new(RichText::new(&file.note).color(theme::WARNING)).truncate(),
                )
                .on_hover_text(&file.note);
            }
        });
        if action == Action::Keep {
            ui.weak("下方为候选内容。保留时不会覆盖现有文件。");
        }
    }
    code_viewer::show(
        ui,
        ("candidate-content", &file.candidate.path),
        &String::from_utf8_lossy(&file.candidate.bytes),
        preview_language(path),
    );
}

fn preview_language(path: &Path) -> &str {
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    match extension {
        "h" | "H" | "c" | "C" => "C",
        // XDC configuration uses JavaScript. Generated .m files are never Objective-C.
        "cfg" if path.ends_with("c6655.cfg") => "JavaScript",
        "m" => "MATLAB",
        _ => extension,
    }
}

fn outcome_color(outcome: &Outcome) -> egui::Color32 {
    match outcome {
        Outcome::Failed => theme::ERROR,
        Outcome::NotAttempted => theme::WARNING,
        Outcome::Skipped | Outcome::Kept => theme::MUTED,
        _ => theme::ACCENT,
    }
}

fn show_report(ui: &mut Ui, report: &CommitReport, cleanup: bool) {
    let operation = if cleanup { "清理" } else { "生成" };
    if report.success {
        ui.label(format!("{operation}完成 · {} 个文件", report.files.len()));
    } else {
        ui.colored_label(theme::ERROR, format!("{operation}未完成"));
    }
    ScrollArea::both()
        .id_salt("generation-results")
        .show(ui, |ui| {
            for file in &report.files {
                ui.horizontal(|ui| {
                    let color = outcome_color(&file.outcome);
                    ui.add_sized(
                        [64., theme::ROW_HEIGHT],
                        egui::Label::new(RichText::new(file.outcome.label()).color(color))
                            .halign(Align::Min),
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
