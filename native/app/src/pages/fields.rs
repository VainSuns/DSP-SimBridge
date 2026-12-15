use super::PageState;
use egui::{Response, Ui};
pub use simbridge_ui::form::{form, pair, readonly, row, section};
use simbridge_ui::{icons, theme, widgets};

pub fn icon_heading(ui: &mut Ui, icon: &str, title: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::GROUP_GAP;
        ui.add(egui::WidgetAtom::new(icons::centered_glyph(
            icon,
            16.,
            Some(theme::ACCENT),
        )));
        ui.add(egui::Label::new(egui::RichText::new(title).font(theme::section_font())).truncate())
            .on_hover_text(title);
    });
}

pub fn numeric(
    ui: &mut Ui,
    label: &str,
    key: &'static str,
    editor: egui::DragValue<'_>,
    state: &mut PageState,
) -> bool {
    row(ui, label, |ui| {
        let size = egui::vec2(ui.available_width(), theme::ROW_HEIGHT);
        // DragValue uses a centered button until it enters text editing.
        let response = ui.add(editor.suffix(egui::Atom::grow()).min_size(size));
        focus(&response, key, state);
        response.changed()
    })
}

pub fn text(
    ui: &mut Ui,
    label: &str,
    key: &'static str,
    value: &mut String,
    state: &mut PageState,
) -> bool {
    row(ui, label, |ui| {
        let response = ui.add(
            egui::TextEdit::singleline(value)
                .id_salt(key)
                .desired_width(f32::INFINITY),
        );
        focus(&response, key, state);
        response.changed()
    })
}

pub fn focus(response: &Response, key: &'static str, state: &mut PageState) {
    if state.focus_field == Some(key) {
        response.request_focus();
        response.scroll_to_me(Some(egui::Align::Center));
        state.focus_field = None;
    }
}

pub fn choice(
    ui: &mut Ui,
    label: &str,
    key: &'static str,
    value: &mut String,
    options: &[&str],
    state: &mut PageState,
) -> bool {
    row(ui, label, |ui| {
        let mut changed = false;
        let response = egui::ComboBox::from_id_salt(key)
            .selected_text(if value.is_empty() {
                "未选择"
            } else {
                value.as_str()
            })
            .width(ui.available_width())
            .truncate()
            .show_ui(ui, |ui| {
                for option in options {
                    changed |= ui
                        .selectable_value(value, (*option).into(), *option)
                        .changed();
                }
            })
            .response;
        focus(&response, key, state);
        changed
    })
}

pub fn path(
    ui: &mut Ui,
    label: &str,
    key: &'static str,
    hint: &str,
    value: &mut String,
    state: &mut PageState,
) -> (bool, bool) {
    const BROWSE_WIDTH: f32 = 96.;
    row(ui, label, |ui| {
        let scrollbar = ui.spacing().scroll.bar_width + 4.;
        let width = (ui.available_width() - scrollbar - BROWSE_WIDTH - ui.spacing().item_spacing.x)
            .max(48.);
        let response = ui.add_sized(
            [width, theme::ROW_HEIGHT],
            egui::TextEdit::singleline(value)
                .id_salt(key)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        );
        focus(&response, key, state);
        let mut changed = response.changed();
        if response.lost_focus() {
            if let Ok(normalized) = crate::project_paths::normalize_path(value) {
                changed |= *value != normalized;
                *value = normalized;
            }
        }
        if !value.is_empty() {
            response.on_hover_text(value.as_str());
        }
        let browse = ui
            .add_sized(
                [BROWSE_WIDTH, theme::ROW_HEIGHT],
                widgets::icon_button(icons::FOLDER_OPEN, "浏览…"),
            )
            .clicked();
        (changed, browse)
    })
}
