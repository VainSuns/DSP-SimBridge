//! Lucide Static 1.61.0. Original font and ISC/MIT notices are in assets/lucide.
use egui::{Atom, AtomExt, Color32, FontData, FontDefinitions, FontFamily, FontId, Vec2};

pub const FONT: &str = "Lucide";
pub const FOLDER: &str = "\u{e0d7}";
pub const FOLDER_OPEN: &str = "\u{e247}";
pub const FILE_PLUS: &str = "\u{e0c9}";
pub const SAVE: &str = "\u{e14d}";
pub const SAVE_ALL: &str = "\u{e40f}";
pub const SETTINGS: &str = "\u{e154}";
pub const HAMMER: &str = "\u{e0ec}";
pub const BRACES: &str = "\u{e36a}";
pub const FOLDER_SYNC: &str = "\u{e4c9}";
pub const CIRCLE_STOP: &str = "\u{e083}";
pub const CPU: &str = "\u{e0a9}";
pub const CIRCUIT_BOARD: &str = "\u{e403}";
pub const ADD: &str = "\u{e13d}";
pub const CHECK: &str = "\u{e06c}";
pub const EDIT: &str = "\u{e1f9}";
pub const COPY: &str = "\u{e09e}";
pub const DELETE: &str = "\u{e18e}";
pub const ARROW_UP: &str = "\u{e04a}";
pub const ARROW_DOWN: &str = "\u{e042}";
pub const CHEVRON_DOWN: &str = "\u{e06d}";
pub const ELLIPSIS: &str = "\u{e0b6}";
pub const INFO: &str = "\u{e0f9}";
pub const WARNING: &str = "\u{e193}";
pub const ERROR: &str = "\u{e077}";
pub const FUNCTION: &str = "\u{e22d}";
pub const PLUG: &str = "\u{e37f}";
pub const UNPLUG: &str = "\u{e45d}";
pub const WRENCH: &str = "\u{e1b1}";
pub const TERMINAL: &str = "\u{e20a}";
pub const FOLDER_OUTPUT: &str = "\u{e337}";
pub const ETHERNET: &str = "\u{e620}";
pub const CABLE: &str = "\u{e4e3}";
pub const CODE: &str = "\u{e093}";
pub const FILE_CODE: &str = "\u{e0c3}";
pub const FILE_SEARCH: &str = "\u{e0cb}";
pub const CLOSE: &str = "\u{e1b2}";
pub const LOG_OUT: &str = "\u{e10e}";
pub const FILE_OUTPUT: &str = "\u{e0c8}";
pub const REFRESH: &str = "\u{e145}";
pub const MESSAGES: &str = "\u{e117}";
pub const HELP: &str = "\u{e082}";
pub const LICENSE: &str = include_str!("../assets/lucide/LICENSE");

pub(crate) fn install(fonts: &mut FontDefinitions) {
    fonts.font_data.insert(
        FONT.into(),
        FontData::from_static(include_bytes!("../assets/lucide/lucide.ttf")).into(),
    );
    fonts
        .families
        .insert(FontFamily::Name(FONT.into()), vec![FONT.into()]);
}

pub fn centered_glyph(icon: &str, size: f32, color: Option<Color32>) -> Atom<'static> {
    let icon = icon.to_owned();
    Atom::paint(Vec2::splat(size), move |ui, args| {
        let color = color.unwrap_or(args.fallback_text_color);
        let galley = ui.painter().layout_no_wrap(
            icon.clone(),
            FontId::new(size, FontFamily::Name(FONT.into())),
            color,
        );
        // Font line boxes include baseline space outside the visible icon.
        let origin = args.rect.center() - galley.mesh_bounds.center().to_vec2();
        ui.painter().galley(origin, galley, color);
    })
}

pub fn toolbar_glyph(icon: &str) -> Atom<'static> {
    centered_glyph(icon, 16., None).atom_size(Vec2::splat(18.))
}
