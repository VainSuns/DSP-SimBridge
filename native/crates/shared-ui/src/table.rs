//! Viewer-style table geometry and cells; selection and editing stay with each page.
use crate::theme::*;
use egui::*;

pub struct Columns {
    widths: Vec<f32>,
}

impl Columns {
    pub fn new(widths: impl IntoIterator<Item = f32>) -> Self {
        Self {
            widths: widths.into_iter().collect(),
        }
    }

    pub fn weighted(width: f32, weights: impl IntoIterator<Item = f32>) -> Self {
        let weights = weights.into_iter().collect::<Vec<_>>();
        let total = weights.iter().sum::<f32>().max(1.);
        Self::new(weights.into_iter().map(|weight| width * weight / total))
    }

    pub fn width(&self) -> f32 {
        self.widths.iter().sum()
    }

    pub fn cells(&self, rect: Rect) -> impl Iterator<Item = Rect> + '_ {
        let mut x = rect.left();
        self.widths.iter().map(move |&width| {
            let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(width, rect.height()));
            x += width;
            cell
        })
    }

    pub fn header<'a>(
        &self,
        ui: &mut Ui,
        rect: Rect,
        titles: impl IntoIterator<Item = &'a str>,
        scroll_x: f32,
    ) {
        self.header_with_alignment(ui, rect, titles, scroll_x, Align::Center);
    }

    pub fn header_left<'a>(
        &self,
        ui: &mut Ui,
        rect: Rect,
        titles: impl IntoIterator<Item = &'a str>,
        scroll_x: f32,
    ) {
        self.header_with_alignment(ui, rect, titles, scroll_x, Align::Min);
    }

    fn header_with_alignment<'a>(
        &self,
        ui: &mut Ui,
        rect: Rect,
        titles: impl IntoIterator<Item = &'a str>,
        scroll_x: f32,
        align: Align,
    ) {
        let mut header = ui.new_child(UiBuilder::new().max_rect(rect));
        header.set_clip_rect(ui.clip_rect().intersect(rect));
        header.painter().rect_filled(rect, 0., TOOLBAR);
        header
            .painter()
            .hline(rect.x_range(), rect.bottom(), Stroke::new(1., DIVIDER));
        for (cell, title) in self.cells(rect.translate(vec2(-scroll_x, 0.))).zip(titles) {
            aligned_text_cell(
                &mut header,
                cell,
                RichText::new(title).font(section_font()),
                align,
            );
            header.painter().vline(
                cell.right(),
                rect.shrink2(vec2(0., 5.)).y_range(),
                Stroke::new(1., DIVIDER.gamma_multiply(0.65)),
            );
        }
    }

    pub fn row<'a>(&self, ui: &mut Ui, rect: Rect, values: impl IntoIterator<Item = &'a str>) {
        for (cell, value) in self.cells(rect).zip(values) {
            text_cell(ui, cell, RichText::new(value)).on_hover_text(value);
        }
    }
}

pub fn selectable_row(ui: &mut Ui, selected: bool) -> Response {
    let response = ui.add(
        Button::selectable(selected, "")
            .corner_radius(0)
            .stroke(Stroke::NONE)
            .min_size(vec2(ui.available_width(), ROW_HEIGHT)),
    );
    if response.has_focus() {
        ui.painter().vline(
            response.rect.left() + 1.,
            response.rect.shrink2(vec2(0., 4.)).y_range(),
            Stroke::new(2., ACCENT),
        );
    }
    response
}

pub fn text_cell(ui: &mut Ui, rect: Rect, text: RichText) -> Response {
    aligned_text_cell(ui, rect, text, Align::Center)
}

pub fn text_cell_left(ui: &mut Ui, rect: Rect, text: RichText) -> Response {
    aligned_text_cell(ui, rect, text, Align::Min)
}

fn aligned_text_cell(ui: &mut Ui, rect: Rect, text: RichText, align: Align) -> Response {
    let rect = rect.shrink2(vec2(6., 0.));
    let size = WidgetText::from(text.clone())
        .into_galley(
            ui,
            Some(TextWrapMode::Truncate),
            rect.width().max(0.),
            TextStyle::Body,
        )
        .size();
    let text_rect = Align2([align, Align::Center]).align_size_within_rect(size, rect);
    let mut cell = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    cell.set_clip_rect(ui.clip_rect().intersect(rect));
    cell.place(
        text_rect,
        Label::new(text)
            .truncate()
            .show_tooltip_when_elided(false)
            .halign(align)
            .selectable(false),
    )
}

pub fn editor<R>(
    ui: &mut Ui,
    rect: Rect,
    column: usize,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let rect = rect.shrink2(vec2(4., 2.));
    ui.scope_builder(
        UiBuilder::new()
            .id_salt(column)
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(rect));
            ui.spacing_mut().interact_size.y = rect.height();
            ui.spacing_mut().button_padding = vec2(4., 2.);
            ui.visuals_mut().text_edit_bg_color = Some(Color32::TRANSPARENT);
            let inactive = &mut ui.visuals_mut().widgets.inactive;
            inactive.bg_fill = Color32::TRANSPARENT;
            inactive.weak_bg_fill = Color32::TRANSPARENT;
            inactive.bg_stroke = Stroke::NONE;
            add(ui)
        },
    )
}
