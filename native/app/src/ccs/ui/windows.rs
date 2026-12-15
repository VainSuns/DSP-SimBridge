use crate::{
    chrome::WriteTone,
    output::{Action, Preview},
};
use egui::{Context, Label, RichText, ScrollArea, Ui, Window};
use simbridge_ui::{code_viewer, icons, theme, widgets};
use std::{fs, path::Path};

pub(super) fn source(ctx: &Context, path: &Path, line: usize, open: &mut bool) {
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    Window::new("编译诊断 · 源码")
        .id(egui::Id::unique("diagnostic-source"))
        .open(open)
        .frame(widgets::dialog_frame())
        .title_frame(widgets::window_title_frame())
        .default_size([760., 440.])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::WidgetAtom::new(icons::centered_glyph(
                    icons::FILE_CODE,
                    16.,
                    Some(theme::ACCENT),
                )));
                ui.colored_label(theme::WARNING, format!("第 {line} 行"));
                ui.add(
                    Label::new(RichText::new(name.as_ref()).font(theme::section_font())).truncate(),
                )
                .on_hover_text(name.as_ref());
            });
            path_label(ui, path);
            let src = match fs::read_to_string(path) {
                Ok(src) => src,
                Err(err) => {
                    ui.colored_label(theme::ERROR, format!("无法读取源文件，{err}"));
                    return;
                }
            };
            let skip = line.saturating_sub(10);
            let excerpt = src.lines().skip(skip).take(21).collect::<Vec<_>>();
            if line == 0 || line - skip > excerpt.len() {
                ui.colored_label(theme::WARNING, "诊断行号超出当前文件范围，源码可能已更改。");
            }
            let language = match path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
            {
                "c" | "h" | "C" | "H" | "inc" => "C",
                "cfg" => "JavaScript",
                "m" => "MATLAB",
                other => other,
            };
            code_viewer::show_context(
                ui,
                ("diagnostic", path, line),
                &excerpt.join("\n"),
                language,
                skip + 1,
                Some(line),
            );
        });
}

fn path_label(ui: &mut Ui, path: &Path) {
    let text = path.display().to_string();
    ui.add(Label::new(RichText::new(&text).color(theme::MUTED)).truncate())
        .on_hover_text(text);
}

pub(super) fn review(ctx: &Context, p: &mut Preview) -> Option<bool> {
    let mut decision = None;
    Window::new("核对工程文件")
        .collapsible(false)
        .frame(widgets::dialog_frame())
        .title_frame(widgets::window_title_frame())
        .default_size([740., 510.])
        .show(ctx, |ui| {
            let count = p.files.iter().filter(|f| !f.choices.is_empty()).count();
            let pending = p
                .files
                .iter()
                .filter(|f| f.action == Action::Decide)
                .count();
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("需核对文件 · {count}")).font(theme::section_font()),
                );
                if pending > 0 {
                    ui.colored_label(theme::WARNING, format!("待确认 · {pending}"));
                }
            });
            let height = (ui.available_height() - 2. * theme::ROW_HEIGHT - 36.).max(48.);
            ScrollArea::vertical()
                .id_salt("review-body")
                .auto_shrink([false, true])
                .max_height(height)
                .min_scrolled_height(0.)
                .show(ui, |ui| {
                    if !p.adoption().is_empty() {
                        ui.checkbox(p.approve_adoption(), "确认接管已有输出目录");
                        for path in p.adoption() {
                            ui.add(Label::new(path.display().to_string()).wrap());
                        }
                    }
                    if !p.unknown().is_empty() {
                        ui.colored_label(
                            theme::WARNING,
                            format!("未登记的源码 · {}", p.unknown().len()),
                        );
                        for path in p.unknown() {
                            ui.add(Label::new(path.display().to_string()).wrap());
                        }
                    }
                    for i in 0..p.files.len() {
                        if p.files[i].choices.is_empty() {
                            continue;
                        }
                        ui.push_id(i, |ui| {
                            ui.separator();
                            let f = &mut p.files[i];
                            let path = &f.candidate.path;
                            let name = path
                                .file_name()
                                .unwrap_or(path.as_os_str())
                                .to_string_lossy();
                            ui.horizontal(|ui| {
                                ui.add(egui::WidgetAtom::new(icons::centered_glyph(
                                    icons::FILE_CODE,
                                    16.,
                                    Some(theme::ACCENT),
                                )));
                                ui.add(
                                    Label::new(
                                        RichText::new(name.as_ref()).font(theme::section_font()),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(path.display().to_string());
                            });
                            if let Some(parent) = path.parent() {
                                path_label(ui, parent);
                            }
                            if !f.note.is_empty() {
                                ui.colored_label(theme::WARNING, &f.note);
                            }
                            ui.horizontal_wrapped(|ui| {
                                for &action in &f.choices {
                                    let label = if action == Action::Replace {
                                        "归档并替换"
                                    } else {
                                        action.label()
                                    };
                                    let text = match WriteTone::for_action(action, &f.choices) {
                                        WriteTone::Warning => {
                                            RichText::new(label).color(theme::WARNING)
                                        }
                                        WriteTone::Danger => {
                                            RichText::new(label).color(theme::ERROR)
                                        }
                                        WriteTone::Primary => RichText::new(label),
                                    };
                                    ui.selectable_value(&mut f.action, action, text);
                                }
                            });
                            egui::CollapsingHeader::new("查看差异（− 本地 / + 生成）")
                                .id_salt(path)
                                .show(ui, |ui| {
                                    let local =
                                        String::from_utf8_lossy(p.existing(i).unwrap_or_default());
                                    let new = String::from_utf8_lossy(&p.files[i].candidate.bytes);
                                    diff(ui, &local, &new);
                                });
                        });
                    }
                });
            widgets::dialog_actions(ui);
            ui.weak("覆盖冲突文件前会自动归档。");
            let adopted = p.adoption().is_empty() || *p.approve_adoption();
            let ready = adopted && p.files.iter().all(|f| f.action != Action::Decide);
            widgets::dialog_buttons(ui, |ui| {
                if ui
                    .add_enabled(
                        ready,
                        WriteTone::for_preview(p).button(icons::CHECK, "继续生成"),
                    )
                    .on_disabled_hover_text(if adopted {
                        "请先选择待确认文件的处理方式"
                    } else {
                        "请先确认接管已有输出目录"
                    })
                    .clicked()
                {
                    decision = Some(true);
                }
                if ui.button("取消此目标").clicked() {
                    decision = Some(false);
                }
            });
        });
    decision
}

fn diff(ui: &mut Ui, local: &str, new: &str) {
    let a: Vec<_> = local.lines().collect();
    let b: Vec<_> = new.lines().collect();
    egui::Frame::NONE
        .fill(theme::TOOLBAR)
        .inner_margin(8)
        .corner_radius(4)
        .show(ui, |ui| {
            ScrollArea::both()
                .max_height(220.)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.;
                    for n in 0..a.len().max(b.len()) {
                        if a.get(n) != b.get(n) {
                            for (sign, color, text) in [
                                ("−", theme::ERROR, a.get(n)),
                                ("+", theme::ACCENT, b.get(n)),
                            ] {
                                if let Some(text) = text {
                                    let line =
                                        RichText::new(format!("{sign} {:>5}  {text}", n + 1))
                                            .monospace()
                                            .color(color);
                                    ui.add(Label::new(line).extend().selectable(true));
                                }
                            }
                        }
                    }
                    if a == b {
                        ui.weak("按行比较未发现文本差异。");
                    }
                });
        });
}
