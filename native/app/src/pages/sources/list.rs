use crate::{
    model::{Id, SourceConfig, SourceMode},
    sources::builtins::Catalog,
};
use egui::{RichText, Ui};
use simbridge_ui::{table, theme};
use std::path::Path;

pub(super) struct Row<'a> {
    pub id: Id,
    pub name: &'a str,
    pub source: &'a SourceConfig,
}

fn implementation<'a>(source: &'a SourceConfig, catalog: &Catalog) -> &'a str {
    match source.mode {
        SourceMode::GeneratedExample => catalog
            .find(source.builtin.as_deref())
            .map_or("请重新选择", |item| item.label),
        SourceMode::ExternalCopy | SourceMode::ExternalReference => Path::new(&source.path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("未选择文件"),
        SourceMode::Manual => "—",
    }
}

pub(super) fn show(
    ui: &mut Ui,
    label: &str,
    rows: &[Row<'_>],
    catalog: &Catalog,
    selected: &mut Option<Id>,
    reveal: bool,
) {
    let reset = !rows.iter().any(|item| Some(item.id) == *selected);
    if reset {
        *selected = rows.first().map(|item| item.id);
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        let width = (ui.available_width() - ui.spacing().scroll.allocated_width()).max(360.);
        let name = (width * 0.34).max(108.);
        let columns = table::Columns::new([name, 116., width - name - 116.]);
        let (mut header, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::ROW_HEIGHT),
            egui::Sense::hover(),
        );
        let list = egui::ScrollArea::both()
            .id_salt("source-list")
            .max_height(8. * theme::ROW_HEIGHT)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_min_width(columns.width());
                for item in rows {
                    ui.push_id(item.id, |ui| {
                        let active = *selected == Some(item.id);
                        let row = table::selectable_row(ui, active);
                        if row.clicked() {
                            *selected = Some(item.id);
                        }
                        if active && (reveal || reset) {
                            row.scroll_to_me(None);
                        }
                        let text = implementation(item.source, catalog);
                        let mode = item.source.mode;
                        row.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Row,
                                row.enabled(),
                                active,
                                format!("{} · {} · {text}", item.name, mode.label()),
                            )
                        });
                        let missing = match mode {
                            SourceMode::GeneratedExample => {
                                catalog.find(item.source.builtin.as_deref()).is_none()
                            }
                            SourceMode::ExternalCopy => item.source.path.is_empty(),
                            _ => false,
                        };
                        let values = [item.name, mode.label(), text];
                        for (index, (cell, value)) in
                            columns.cells(row.rect).zip(values).enumerate()
                        {
                            let hint = if index == 2 && !item.source.path.is_empty() {
                                item.source.path.as_str()
                            } else {
                                value
                            };
                            let color = match index {
                                1 if mode == SourceMode::ExternalReference => theme::WARNING,
                                2 if missing => theme::WARNING,
                                0 if active => theme::ACCENT,
                                1 | 2 if !active => theme::MUTED,
                                _ => theme::TEXT,
                            };
                            table::text_cell_left(ui, cell, RichText::new(value).color(color))
                                .on_hover_text(hint);
                        }
                    });
                }
            });
        header.max.x = list.inner_rect.right();
        columns.header_left(
            ui,
            header,
            [
                &format!("{label} · {}", rows.len()),
                "源码方式",
                "内置实现 / 文件名",
            ],
            list.state.unclamped_offset().x,
        );
    });
    ui.add_space(12.);
}
