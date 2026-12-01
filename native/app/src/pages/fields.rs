use super::PageState;
use egui::{Response, Ui};
pub use simbridge_ui::form::{form, pair, readonly, row, section};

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
    value: &mut String,
    state: &mut PageState,
) -> (bool, bool) {
    row(ui, label, |ui| {
        let width = (ui.available_width() - 68.).max(40.);
        let response = ui.add(
            egui::TextEdit::singleline(value)
                .id_salt(key)
                .desired_width(width),
        );
        focus(&response, key, state);
        let mut changed = response.changed();
        if response.lost_focus() {
            if let Ok(normalized) = crate::project_paths::normalize_path(value) {
                changed |= *value != normalized;
                *value = normalized;
            }
        }
        let browse = ui.add(egui::Button::new("浏览…")).clicked();
        (changed, browse)
    })
}
