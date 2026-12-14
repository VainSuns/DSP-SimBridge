//! Selectable read-only code with a fixed line-number gutter.
mod syntax;

use crate::theme;
use egui::{
    pos2, vec2, Align2, FontId, Frame, Galley, Label, Rect, ScrollArea, Stroke, TextStyle, Ui,
};

/// Show one document. Use a stable key per file and a syntax name or extension.
/// Unrecognized languages use plain text.
pub fn show(ui: &mut Ui, key: impl egui::AsIdSalt, code: &str, language: &str) {
    let font = TextStyle::Monospace.resolve(ui.style());
    let job = syntax::layout(ui, &font, code, language);
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let digits = galley.rows.len().to_string();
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
                    .show(ui, |ui| ui.add(Label::new(galley.clone()).selectable(true)));
                let gutter = Rect::from_x_y_ranges(gutter.x_range(), view.inner_rect.y_range());
                line_numbers(ui, gutter, view.inner.rect.top(), &galley, font);
            });
        });
}

// Use actual row positions so blank lines and fallback fonts stay aligned.
// Painting separately also keeps the numbers out of clipboard selections.
fn line_numbers(ui: &Ui, gutter: Rect, top: f32, galley: &Galley, font: FontId) {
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
            index + 1,
            font.clone(),
            theme::MUTED,
        );
    }
}
