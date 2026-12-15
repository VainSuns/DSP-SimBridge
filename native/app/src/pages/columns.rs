use egui::Ui;
use simbridge_ui::theme;

pub(super) enum Change {
    Reset,
    Move(f32),
}

pub(super) fn divider(
    ui: &mut Ui,
    id: egui::Id,
    header: egui::Rect,
    x: f32,
    label: &str,
) -> Option<Change> {
    let handle = egui::Rect::from_center_size(
        egui::pos2(x, header.center().y),
        egui::vec2(10., header.height()),
    )
    .intersect(header)
    .intersect(ui.clip_rect());
    if !handle.is_positive() {
        return None;
    }
    let divider = ui
        .interact(handle, id, egui::Sense::click_and_drag())
        .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal)
        .on_hover_text("拖动调整列宽，双击恢复默认列宽。选中后可用左右键微调。");
    divider.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Splitter,
            divider.enabled(),
            format!("调整{label}列宽"),
        )
    });
    if divider.clicked() {
        divider.request_focus();
    }
    if divider.hovered() || divider.dragged() || divider.has_focus() {
        ui.painter()
            .vline(x, header.y_range(), egui::Stroke::new(2., theme::ACCENT));
    }
    if divider.double_clicked() {
        return Some(Change::Reset);
    }
    if divider.dragged() {
        return Some(Change::Move(divider.drag_delta().x));
    }
    if divider.has_focus() && divider.enabled() {
        return ui.input_mut(|input| {
            if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                Some(Change::Move(-4.))
            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                Some(Change::Move(4.))
            } else {
                None
            }
        });
    }
    None
}

// Restore saved widths from the right. The first column absorbs window resizing.
pub(super) fn widths<const N: usize>(
    ui: &Ui,
    key: egui::Id,
    defaults: [f32; N],
    minimum: [f32; N],
) -> [f32; N] {
    let mut widths = ui
        .data(|data| data.get_temp::<[f32; N]>(key))
        .unwrap_or(defaults);
    let mut free = (defaults.iter().sum::<f32>() - minimum.iter().sum::<f32>()).max(0.);
    for i in (1..N).rev() {
        let extra = (widths[i] - minimum[i]).clamp(0., free);
        widths[i] = minimum[i] + extra;
        free -= extra;
    }
    widths[0] = minimum[0] + free;
    widths
}

pub(super) fn resize<const N: usize>(
    ui: &mut Ui,
    key: egui::Id,
    header: egui::Rect,
    scroll: f32,
    mut widths: [f32; N],
    minimum: [f32; N],
    labels: &[&str],
) {
    let mut x = header.left() - scroll;
    for (i, label) in labels.iter().enumerate() {
        x += widths[i];
        match divider(ui, key.with(i), header, x, label) {
            None => continue,
            Some(Change::Reset) => ui.data_mut(|data| data.remove::<[f32; N]>(key)),
            Some(Change::Move(delta)) => {
                let delta = delta.clamp(
                    -(widths[i] - minimum[i]).max(0.),
                    (widths[i + 1] - minimum[i + 1]).max(0.),
                );
                widths[i] += delta;
                widths[i + 1] -= delta;
                ui.data_mut(|data| data.insert_temp(key, widths));
            }
        }
        ui.ctx().request_repaint();
    }
}
