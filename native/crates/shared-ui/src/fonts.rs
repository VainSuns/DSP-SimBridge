#[cfg(windows)]
use egui::FontData;
use egui::{FontDefinitions, FontFamily};

pub(crate) const MEDIUM: &str = "SimBridge Medium";

pub(crate) fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    crate::icons::install(&mut fonts);
    let mut regular = Vec::new();
    let mut medium = Vec::new();
    #[cfg(windows)]
    {
        let directory = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "C:/Windows".into())
            .join("Fonts");
        if load(&mut fonts, &directory, "Windows UI", "segoeui.ttf", 0) {
            regular.push("Windows UI".into());
        }
        // Local TTC name/OS2 tables confirm face 1 is Microsoft YaHei UI Regular,
        // weight 400 (face 0 is Microsoft YaHei). No collection index is guessed.
        let cjk = if load(&mut fonts, &directory, "Windows CJK UI", "msyh.ttc", 1) {
            Some("Windows CJK UI")
        } else if load(
            &mut fonts,
            &directory,
            "Windows CJK fallback",
            "simhei.ttf",
            0,
        ) {
            Some("Windows CJK fallback")
        } else {
            None
        };
        if let Some(name) = cjk {
            regular.push(name.into());
            // Keep the code font first so Latin text and log columns stay aligned.
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push(name.into());
        }
        // This system has Segoe UI Semibold (600), but no CJK Medium face.
        // The semantic Medium family therefore retains Regular CJK fallback;
        // it does not substitute Bold (700) or synthesize a heavier Chinese face.
        if load(
            &mut fonts,
            &directory,
            "Windows UI Semibold",
            "seguisb.ttf",
            0,
        ) {
            medium.push("Windows UI Semibold".into());
        }
    }
    let fallback = fonts.families.entry(FontFamily::Proportional).or_default();
    regular.append(fallback);
    *fallback = regular.clone();
    medium.extend(regular);
    fonts
        .families
        .insert(FontFamily::Name(MEDIUM.into()), medium);
    ctx.set_fonts(fonts);
}

#[cfg(windows)]
fn load(
    fonts: &mut FontDefinitions,
    directory: &std::path::Path,
    name: &str,
    file: &str,
    index: u32,
) -> bool {
    let Ok(bytes) = std::fs::read(directory.join(file)) else {
        return false;
    };
    let mut data = FontData::from_owned(bytes);
    data.index = index;
    fonts.font_data.insert(name.into(), data.into());
    true
}
