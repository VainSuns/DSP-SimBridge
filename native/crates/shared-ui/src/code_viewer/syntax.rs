//! Read-only syntax definitions and the shared dark code palette.
use egui::{text::LayoutJob, FontId, Ui};
use egui_extras::syntax_highlighting::{highlight_with, CodeTheme, SyntectSettings};
use std::sync::LazyLock;
use syntect::highlighting::{Color, StyleModifier, Theme, ThemeItem};

// egui_extras keys its highlight cache by the settings address.
static SETTINGS: LazyLock<SyntectSettings> = LazyLock::new(|| {
    let mut settings = SyntectSettings::default();
    let mut theme = Theme::default();
    theme.settings.foreground = Some(rgb(0xdedede));
    for (scope, color) in [
        (
            "keyword, storage, constant.language, meta.preprocessor.keyword",
            0x569cd6,
        ),
        ("keyword.control", 0xc586c0),
        ("keyword.operator, punctuation", 0xdedede),
        (
            "entity.name.type, support.type, storage.type.struct, entity.name.class",
            0x4ec9b0,
        ),
        (
            "entity.name.function, support.function, variable.function",
            0xdcdcaa,
        ),
        (
            "variable, support.type.property-name, meta.mapping.key string",
            0x9cdcfe,
        ),
        ("constant.numeric", 0xb5cea8),
        ("string, punctuation.definition.string", 0xce9178),
        ("comment, punctuation.definition.comment", 0x6a9955),
    ] {
        theme.scopes.push(ThemeItem {
            scope: scope.parse().expect("valid built-in syntax selector"),
            style: StyleModifier {
                foreground: Some(rgb(color)),
                ..Default::default()
            },
        });
    }
    // CodeTheme::dark in egui_extras 0.37 selects this slot in the local theme set.
    settings.ts.themes.insert("base16-mocha.dark".into(), theme);
    settings
});

fn rgb(value: u32) -> Color {
    let [_, r, g, b] = value.to_be_bytes();
    Color { r, g, b, a: 255 }
}

pub(super) fn layout(ui: &Ui, font: &FontId, code: &str, language: &str) -> LayoutJob {
    let theme = CodeTheme::dark(font.size).with_font_id(font.clone());
    highlight_with(ui.ctx(), ui.style(), &theme, code, language, &SETTINGS)
}
