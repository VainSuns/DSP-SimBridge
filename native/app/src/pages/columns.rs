use egui::Ui;
use simbridge_ui::theme;

pub(super) fn resize(
    ui: &mut Ui,
    key: egui::Id,
    header: egui::Rect,
    scroll: f32,
    mut widths: [f32; 3],
    minimum: [f32; 3],
    labels: &[&str],
) {
    let mut x = header.left() - scroll;
    for (i, label) in labels.iter().enumerate() {
        x += widths[i];
        let handle = egui::Rect::from_center_size(
            egui::pos2(x, header.center().y),
            egui::vec2(10., header.height()),
        )
        .intersect(header);
        if !handle.is_positive() {
            continue;
        }
        let divider = ui
            .interact(handle, key.with(i), egui::Sense::click_and_drag())
            .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal)
            .on_hover_text("拖动调整列宽，双击恢复默认列宽");
        divider.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Splitter,
                divider.enabled(),
                format!("调整{label}列宽"),
            )
        });
        if divider.hovered() || divider.dragged() {
            ui.painter()
                .vline(x, header.y_range(), egui::Stroke::new(2., theme::ACCENT));
        }
        if divider.double_clicked() {
            ui.data_mut(|data| data.remove::<[f32; 2]>(key));
            ui.ctx().request_repaint();
        } else if divider.dragged() {
            let delta = divider.drag_delta().x.clamp(
                -(widths[i] - minimum[i]).max(0.),
                (widths[i + 1] - minimum[i + 1]).max(0.),
            );
            widths[i] += delta;
            widths[i + 1] -= delta;
            ui.data_mut(|data| data.insert_temp(key, [widths[1], widths[2]]));
            ui.ctx().request_repaint();
        }
    }
}
