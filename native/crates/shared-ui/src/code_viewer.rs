//! Selectable read-only code with a fixed line-number gutter.
mod syntax;

use crate::theme;
use egui::{
    pos2, vec2, Align2, FontId, Frame, Galley, Label, Rect, ScrollArea, Stroke, TextStyle, Ui,
};

/// Show one document. Use a stable key per file and a syntax name or extension.
/// Unrecognized languages use plain text.
pub fn show(ui: &mut Ui, key: impl egui::AsIdSalt, code: &str, language: &str) {
    show_context(ui, key, code, language, 1, None);
}

/// Display an excerpt using original, one-based source line numbers.
pub fn show_context(
    ui: &mut Ui,
    key: impl egui::AsIdSalt,
    code: &str,
    language: &str,
    first_line: usize,
    highlight: Option<usize>,
) {
    let font = TextStyle::Monospace.resolve(ui.style());
    let job = syntax::layout(ui, &font, code, language);
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let digits = (first_line + galley.rows.len().saturating_sub(1)).to_string();
    let width = ui
        .painter()
        .layout_no_wrap(digits, font.clone(), theme::MUTED)
        .size()
        .x;
    Frame::NONE
        .fill(theme::TOOLBAR)
        .stroke(Stroke::new(1., theme::DIVIDER))
        .corner_radius(4)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let (_, gutter) = ui.allocate_space(vec2(width + 8., 0.));
                let view = ScrollArea::both()
                    .id_salt(key)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(row) = highlight
                            .and_then(|line| line.checked_sub(first_line))
                            .and_then(|index| galley.rows.get(index))
                        {
                            let rect = row.rect().translate(ui.next_widget_position().to_vec2());
                            let band =
                                Rect::from_x_y_ranges(ui.clip_rect().x_range(), rect.y_range());
                            ui.painter()
                                .rect_filled(band, 0., theme::WARNING.gamma_multiply(0.16));
                            let id = ui.make_persistent_id(("initial-line", highlight));
                            if ui.data(|data| data.get_temp::<bool>(id)).is_none() {
                                ui.scroll_to_rect(band, Some(egui::Align::Center));
                                ui.data_mut(|data| data.insert_temp(id, true));
                            }
                        }
                        ui.add(Label::new(galley.clone()).selectable(true))
                    });
                let gutter = Rect::from_x_y_ranges(gutter.x_range(), view.inner_rect.y_range());
                line_numbers(
                    ui,
                    gutter,
                    view.inner.rect.top(),
                    &galley,
                    font,
                    first_line,
                    highlight,
                );
            });
        });
}

// Use actual row positions so blank lines and fallback fonts stay aligned.
// Painting separately also keeps the numbers out of clipboard selections.
fn line_numbers(
    ui: &Ui,
    gutter: Rect,
    top: f32,
    galley: &Galley,
    font: FontId,
    first_line: usize,
    highlight: Option<usize>,
) {
    let painter = ui.painter_at(gutter);
    painter.vline(
        gutter.right() - 0.5,
        gutter.y_range(),
        Stroke::new(1., theme::DIVIDER),
    );
    let first = galley
        .rows
        .partition_point(|row| top + row.rect().bottom() < gutter.top());
    for (index, row) in galley.rows.iter().enumerate().skip(first) {
        if top + row.rect().top() > gutter.bottom() {
            break;
        }
        painter.text(
            pos2(gutter.right() - 8., top + row.rect().center().y),
            Align2::RIGHT_CENTER,
            first_line + index,
            font.clone(),
            if highlight == Some(first_line + index) {
                theme::WARNING
            } else {
                theme::MUTED
            },
        );
    }
}
