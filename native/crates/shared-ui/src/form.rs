//! Form layout and labels; field values and validation belong to each application.
use crate::theme;
use egui::Ui;

pub fn form<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.set_max_width(ui.available_width().min(880.));
        ui.spacing_mut().item_spacing = egui::vec2(8., 6.);
        add(ui)
    })
    .inner
}

pub fn pair(ui: &mut Ui, mut field: impl FnMut(&mut Ui, usize)) {
    if ui.available_width() < 640. {
        field(ui, 0);
        field(ui, 1);
    } else {
        ui.columns(2, |columns| {
            field(&mut columns[0], 0);
            field(&mut columns[1], 1);
        });
    }
}

pub fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let label_size = egui::vec2(112., theme::ROW_HEIGHT);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            label_size,
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(label_size);
                ui.add(egui::Label::new(label).truncate());
            },
        );
        add(ui)
    })
    .inner
}

pub fn section(ui: &mut Ui, title: &str) {
    ui.label(egui::RichText::new(title).font(theme::section_font()));
    ui.add_space(4.);
}

pub fn readonly(ui: &mut Ui, label: &str, value: &str) {
    row(ui, label, |ui| {
        ui.add(egui::Label::new(egui::RichText::new(value).color(theme::MUTED)).truncate());
    });
}
