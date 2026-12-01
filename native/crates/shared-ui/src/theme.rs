//! Shared Viewer palette and density, with explicit desktop text families.
use egui::{
    theme::{DefaultStyle, StyleProvider},
    widget_style::{CheckboxStyle, StyleArgs},
    Color32, Stroke,
};

pub const TOOLBAR: Color32 = Color32::from_rgb(18, 24, 33);
pub const PANEL: Color32 = Color32::from_rgb(23, 30, 40);
pub const SURFACE: Color32 = Color32::from_rgb(30, 39, 52);
pub const DIVIDER: Color32 = Color32::from_rgb(58, 66, 78);
pub const TEXT: Color32 = Color32::from_rgb(222, 230, 239);
pub const MUTED: Color32 = Color32::from_rgb(149, 165, 184);
pub const ACCENT: Color32 = Color32::from_rgb(105, 173, 231);
pub const SELECTED: Color32 = Color32::from_rgb(36, 65, 91);
pub const ERROR: Color32 = Color32::from_rgb(244, 151, 151);
pub const WARNING: Color32 = Color32::from_rgb(220, 187, 117);
pub const ROW_HEIGHT: f32 = 28.;
pub const GROUP_GAP: f32 = 8.;
pub const PANEL_MARGIN: i8 = 12;

pub fn heading_font() -> egui::FontId {
    egui::FontId::new(16., egui::FontFamily::Name(crate::fonts::MEDIUM.into()))
}

pub fn section_font() -> egui::FontId {
    egui::FontId::new(13., egui::FontFamily::Name(crate::fonts::MEDIUM.into()))
}

struct CheckboxTheme;

impl StyleProvider<CheckboxStyle> for CheckboxTheme {
    fn style(&mut self, args: &StyleArgs<'_>) -> CheckboxStyle {
        let mut style: CheckboxStyle = DefaultStyle.style(args);
        style.check_stroke.color = ACCENT;
        style.checkbox_frame.stroke = Stroke::new(1., MUTED.gamma_multiply(0.55));
        style
    }
}

pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    let mut visual = egui::Visuals::dark();
    visual.panel_fill = PANEL;
    visual.window_fill = PANEL;
    visual.extreme_bg_color = TOOLBAR;
    visual.override_text_color = Some(TEXT);
    visual.weak_text_color = Some(MUTED);
    visual.text_edit_bg_color = Some(TOOLBAR);
    visual.selection.bg_fill = SELECTED;
    visual.selection.stroke = Stroke::new(1., TEXT);
    visual.hyperlink_color = ACCENT;
    visual.warn_fg_color = WARNING;
    visual.error_fg_color = ERROR;
    visual.window_corner_radius = 8.into();
    visual.window_stroke = Stroke::new(1., DIVIDER);
    visual.window_highlight_topmost = false;
    visual.widgets.open.weak_bg_fill = TOOLBAR;
    visual.widgets.noninteractive.bg_stroke = Stroke::new(1., DIVIDER);
    visual.widgets.noninteractive.bg_fill = SURFACE;
    visual.widgets.noninteractive.weak_bg_fill = SURFACE;
    visual.widgets.noninteractive.fg_stroke = Stroke::new(1., MUTED);
    visual.widgets.inactive.bg_fill = TOOLBAR;
    visual.widgets.inactive.weak_bg_fill = SURFACE;
    visual.widgets.inactive.bg_stroke = Stroke::new(1., DIVIDER.gamma_multiply(0.65));
    visual.widgets.inactive.fg_stroke = Stroke::new(1., TEXT);
    visual.widgets.hovered.bg_fill = SURFACE;
    visual.widgets.hovered.weak_bg_fill = SURFACE;
    visual.widgets.hovered.bg_stroke = Stroke::new(1., MUTED.gamma_multiply(0.4));
    visual.widgets.hovered.fg_stroke = Stroke::new(1., TEXT);
    visual.widgets.hovered.expansion = 0.;
    visual.widgets.active.bg_fill = SELECTED;
    visual.widgets.active.weak_bg_fill = SELECTED;
    visual.widgets.active.bg_stroke = Stroke::new(1., ACCENT.gamma_multiply(0.6));
    visual.widgets.active.fg_stroke = Stroke::new(1., TEXT);
    visual.widgets.active.expansion = 0.;
    for widget in [
        &mut visual.widgets.inactive,
        &mut visual.widgets.hovered,
        &mut visual.widgets.active,
        &mut visual.widgets.noninteractive,
    ] {
        widget.corner_radius = 4.into();
    }
    visual.popup_shadow = Default::default();
    visual.window_shadow = Default::default();
    ctx.set_visuals(visual);
    ctx.add_widget_theme::<CheckboxStyle>(CheckboxTheme);
    ctx.all_styles_mut(|style| {
        #[cfg(debug_assertions)]
        {
            style.debug.show_unaligned = false;
        }
        style.spacing.item_spacing = egui::vec2(8., 6.);
        style.spacing.button_padding = egui::vec2(10., 5.);
        style.spacing.interact_size.y = ROW_HEIGHT;
        style.spacing.icon_width = 16.;
        style.spacing.icon_width_inner = 10.;
        style.spacing.combo_width = 120.;
        style.spacing.text_edit_width = 210.;
        style.spacing.window_margin = PANEL_MARGIN.into();
        for (kind, font) in [
            (egui::TextStyle::Heading, heading_font()),
            (egui::TextStyle::Body, egui::FontId::proportional(13.)),
            (egui::TextStyle::Button, egui::FontId::proportional(13.)),
            (egui::TextStyle::Small, egui::FontId::proportional(13.)),
            (egui::TextStyle::Monospace, egui::FontId::monospace(13.)),
        ] {
            style.text_styles.insert(kind, font);
        }
    });
    crate::fonts::install(ctx);
    crate::cursor::install(ctx);
}
