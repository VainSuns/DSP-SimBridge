//! Viewer text pointer with an opaque outline for dark backgrounds.
use egui;

pub(crate) fn install(ctx: &egui::Context) {
    ctx.on_end_pass(
        "native-text-pointer",
        std::sync::Arc::new(|ui| {
            let ctx = ui.ctx();
            let image = if ctx.output(|output| output.cursor_icon == egui::CursorIcon::Text) {
                let scale = ctx.pixels_per_point().clamp(0.75, 4.);
                let size = [(12. * scale).round() as u16, (18. * scale).round() as u16];
                let id = egui::Id::unique("native-text-pointer").with(ctx.viewport_id());
                let cached =
                    ctx.data(|data| data.get_temp::<([u16; 2], egui::CustomCursorImage)>(id));
                Some(
                    if let Some((_, image)) = cached.filter(|(old_size, _)| *old_size == size) {
                        image
                    } else {
                        let image = text_pointer(size);
                        ctx.data_mut(|data| data.insert_temp(id, (size, image.clone())));
                        image
                    },
                )
            } else {
                None
            };
            ctx.set_cursor_image(image);
        }),
    );
}

fn text_pointer(size: [u16; 2]) -> egui::CustomCursorImage {
    // Opaque light/dark strokes avoid the system I-beam's screen-inverting mask.
    let mut rgba = Vec::with_capacity(usize::from(size[0]) * usize::from(size[1]) * 4);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let x = x * 16 / size[0];
            let y = y * 24 / size[1];
            let outline = ((6..=9).contains(&x) && (1..=22).contains(&y))
                || ((3..=12).contains(&x) && ((1..=4).contains(&y) || (19..=22).contains(&y)));
            let stroke = ((7..=8).contains(&x) && (2..=21).contains(&y))
                || ((4..=11).contains(&x) && ((2..=3).contains(&y) || (20..=21).contains(&y)));
            rgba.extend_from_slice(if stroke {
                &[255, 255, 255, 255]
            } else if outline {
                &[0, 0, 0, 255]
            } else {
                &[0, 0, 0, 0]
            });
        }
    }
    egui::CustomCursorImage {
        rgba: rgba.into(),
        size,
        hotspot: [size[0] / 2, size[1] / 2],
    }
}
