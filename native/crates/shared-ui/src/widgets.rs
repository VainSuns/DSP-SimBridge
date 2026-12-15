//! Shared desktop controls, independent of any project's commands.
use crate::{icons, theme::*};
use egui::{self, Stroke};

pub const BUTTON_ICON_GAP: f32 = 8.;

pub fn primary_button<'a>(label: impl egui::IntoAtoms<'a>) -> egui::Button<'a> {
    action_button(label, TEXT, SELECTED, ACCENT)
}

pub fn danger_button<'a>(label: impl egui::IntoAtoms<'a>) -> egui::Button<'a> {
    action_button(label, ERROR, egui::Color32::from_rgb(65, 35, 43), ERROR)
}

pub fn warning_button<'a>(label: impl egui::IntoAtoms<'a>) -> egui::Button<'a> {
    action_button(label, WARNING, egui::Color32::from_rgb(61, 48, 28), WARNING)
}

fn action_button<'a>(
    label: impl egui::IntoAtoms<'a>,
    foreground: egui::Color32,
    fill: egui::Color32,
    border: egui::Color32,
) -> egui::Button<'a> {
    let mut atoms = label.into_atoms();
    for atom in atoms.iter_mut() {
        if let egui::AtomKind::Text(text) = &mut atom.kind {
            *text = text.clone().color(foreground);
        }
    }
    egui::Button::new(atoms)
        .gap(BUTTON_ICON_GAP)
        .fill(fill)
        .stroke(Stroke::new(1., border.gamma_multiply(0.6)))
}

pub fn icon_button<'a>(icon: &str, label: &'a str) -> egui::Button<'a> {
    let glyph = icons::toolbar_glyph(icon);
    if label.is_empty() {
        egui::Button::new(glyph).min_size(egui::Vec2::splat(ROW_HEIGHT))
    } else {
        egui::Button::new((glyph, label)).gap(BUTTON_ICON_GAP)
    }
}

pub fn context_menu_button<'a>(icon: &str, label: &'a str) -> egui::Button<'a> {
    let color = (icon == icons::DELETE).then_some(ERROR);
    let text = if let Some(color) = color {
        egui::RichText::new(label).color(color)
    } else {
        egui::RichText::new(label)
    };
    egui::Button::new((icons::centered_glyph(icon, 16., color), text)).gap(10.)
}

pub fn icon_menu(ui: &mut egui::Ui, icon: &str, label: &str, contents: impl FnOnce(&mut egui::Ui)) {
    let response = ui
        .menu_button(icons::centered_glyph(icon, 16., None), |ui| {
            context_menu_style(ui);
            contents(ui);
        })
        .response
        .on_hover_text(label)
        .on_disabled_hover_text(label);
    label_icon(&response, label);
}

pub fn label_icon(response: &egui::Response, label: &str) {
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, response.enabled(), label));
}

pub fn editor_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(PANEL)
        .inner_margin(egui::Margin::symmetric(20, 12))
}

pub fn navigation_frame() -> egui::Frame {
    egui::Frame::NONE.fill(TOOLBAR)
}

pub fn navigation_branch_header(
    ui: &mut egui::Ui,
    state: &mut egui::collapsing_header::CollapsingState,
    label: &str,
    contents: impl FnOnce(&mut egui::Ui) -> bool,
) -> egui::Response {
    ui.horizontal(|ui| {
        let background = ui.painter().add(egui::Shape::Noop);
        let arrow = state.show_toggle_button(ui, |ui, openness, response| {
            let color = if response.hovered() || response.has_focus() {
                TEXT
            } else {
                MUTED
            };
            let rotation = egui::emath::Rot2::from_angle(openness * std::f32::consts::FRAC_PI_2);
            let points = [
                egui::vec2(-2., -4.),
                egui::vec2(2., 0.),
                egui::vec2(-2., 4.),
            ]
            .map(|point| response.rect.center() + rotation * point);
            ui.painter()
                .add(egui::Shape::line(points.to_vec(), Stroke::new(1.5, color)));
        });
        if arrow.hovered() || arrow.has_focus() {
            ui.painter().set(
                background,
                egui::Shape::rect_filled(arrow.rect, 3., SURFACE),
            );
        }
        if contents(ui) {
            state.toggle(ui);
        }
        arrow.widget_info(|| {
            let action = if state.is_open() { "折叠" } else { "展开" };
            egui::WidgetInfo::labeled(
                egui::Role::DisclosureTriangle,
                arrow.enabled(),
                format!("{action} {label}"),
            )
        });
    })
    .response
}

pub fn navigation_row<'a>(
    ui: &mut egui::Ui,
    selected: bool,
    label: impl egui::IntoAtoms<'a>,
) -> egui::Response {
    let mut label = label.into_atoms();
    // A flexible name already fills the space before trailing status icons.
    if !label.iter().any(|atom| atom.grow) {
        label.push_right(egui::Atom::grow());
    }
    let mut button = egui::Button::selectable(selected, label)
        .gap(BUTTON_ICON_GAP)
        .frame_when_inactive(selected)
        .corner_radius(3)
        .truncate();
    if selected {
        button = button.fill(SELECTED);
    }
    let response = ui.add_sized([ui.available_width(), ui.spacing().interact_size.y], button);
    if selected {
        ui.painter().vline(
            response.rect.left() + 1.,
            response.rect.shrink2(egui::vec2(0., 4.)).y_range(),
            Stroke::new(2., ACCENT),
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.shrink(1.),
            4.,
            Stroke::new(1., ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    response
}

pub fn dialog_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(PANEL)
        .inner_margin(16)
        .corner_radius(8)
        .stroke(Stroke::new(1., DIVIDER))
}

pub fn menu_bar_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(TOOLBAR)
        .inner_margin(egui::Margin::symmetric(8, 4))
}

pub fn toolbar_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(PANEL)
        .inner_margin(egui::Margin::symmetric(PANEL_MARGIN, 8))
}

pub fn status_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(TOOLBAR)
        .inner_margin(egui::Margin::symmetric(10, 3))
}

pub fn window_title_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(TOOLBAR)
        .inner_margin(egui::Margin::symmetric(PANEL_MARGIN, 8))
}

pub fn tab(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    tab_button(ui, selected, None, label)
}

pub fn icon_tab(ui: &mut egui::Ui, selected: bool, icon: &str, label: &str) -> egui::Response {
    tab_button(ui, selected, Some(icon), label)
}

fn tab_button(
    ui: &mut egui::Ui,
    selected: bool,
    icon: Option<&str>,
    label: &str,
) -> egui::Response {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(10., 4.);
        let color = if !ui.is_enabled() {
            MUTED.gamma_multiply(0.5)
        } else if selected {
            ACCENT
        } else {
            MUTED
        };
        let text = egui::RichText::new(label).color(color);
        let button = match icon {
            Some(icon) => egui::Button::new((icons::centered_glyph(icon, 16., Some(color)), text))
                .gap(BUTTON_ICON_GAP),
            None => egui::Button::new(text),
        };
        let response = ui.add(
            button
                .frame_when_inactive(false)
                .min_size(egui::vec2(0., ROW_HEIGHT)),
        );
        if selected {
            ui.painter().hline(
                response.rect.x_range(),
                response.rect.bottom() - 1.,
                Stroke::new(1.5, color),
            );
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Tab, response.enabled(), selected, label)
        });
        response
    })
    .inner
}

pub fn dialog_heading(ui: &mut egui::Ui, title: &str) {
    ui.heading(title);
    ui.add_space(GROUP_GAP);
}

pub fn dialog_actions(ui: &mut egui::Ui) {
    ui.add_space(GROUP_GAP);
    ui.separator();
    ui.add_space(4.);
}

pub fn dialog_buttons<R>(
    ui: &mut egui::Ui,
    buttons: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let size = egui::vec2(
        ui.available_width(),
        ui.spacing().interact_size.y.max(ROW_HEIGHT),
    );
    ui.allocate_ui_with_layout(
        size,
        egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true),
        buttons,
    )
}

pub fn context_menu_style(ui: &mut egui::Ui) {
    // Seed only the sizing pass. The popup then justifies every button to the
    // widest measured row, including its shortcut, before painting and hit testing.
    if ui.is_sizing_pass() {
        ui.set_width(112.);
    }
    let spacing = ui.spacing_mut();
    spacing.interact_size.y = 30.;
    spacing.button_padding = egui::vec2(10., 0.);
    spacing.icon_width = 16.;
    spacing.icon_width_inner = 10.;
    spacing.icon_spacing = 10.;
    spacing.item_spacing.y = 2.;
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    ui.visuals_mut().override_text_color = Some(TEXT);
    ui.visuals_mut().widgets.hovered.weak_bg_fill = SURFACE;
}

/// Compact table header, sharing the same column geometry as editable tables.
pub fn list_header(ui: &mut egui::Ui, columns: &[(&str, f32)]) {
    let table = crate::table::Columns::weighted(
        ui.available_width(),
        columns.iter().map(|(_, weight)| *weight),
    );
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(table.width(), ROW_HEIGHT), egui::Sense::hover());
    table.header_left(ui, rect, columns.iter().map(|(title, _)| *title), 0.);
}

pub fn list_row(ui: &mut egui::Ui, selected: bool, columns: &[(&str, f32)]) -> egui::Response {
    let table = crate::table::Columns::weighted(
        ui.available_width(),
        columns.iter().map(|(_, weight)| *weight),
    );
    let response = crate::table::selectable_row(ui, selected);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::Row,
            response.enabled(),
            selected,
            columns
                .iter()
                .map(|(text, _)| *text)
                .collect::<Vec<_>>()
                .join(" · "),
        )
    });
    for (cell, (text, _)) in table.cells(response.rect).zip(columns) {
        crate::table::text_cell_left(ui, cell, egui::RichText::new(*text)).on_hover_text(*text);
    }
    response
}
