//! Visual language: bundled typefaces and a restrained dark theme.

use egui::{Color32, FontFamily, FontId, Stroke, TextStyle};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::i18n::Language;

pub const FAMILY_HEADING: &str = "heading";

pub const FAMILY_CLOCK_MONOLIGHT: &str = "clock-monolight";
pub const FAMILY_CLOCK_MONO: &str = "clock-mono";
pub const FAMILY_CLOCK_SANS: &str = "clock-sans";
pub const FAMILY_CLOCK_SANSBOLD: &str = "clock-sansbold";
pub const FAMILY_CLOCK_SEGOE_LIGHT: &str = "clock-segoe-light";
pub const FAMILY_CLOCK_SEGOE_SEMIBOLD: &str = "clock-segoe-semibold";
pub const FAMILY_CLOCK_CONSOLAS: &str = "clock-consolas";
pub const FAMILY_CLOCK_GEORGIA: &str = "clock-georgia";
pub const FAMILY_CLOCK_IMPACT: &str = "clock-impact";
pub const FAMILY_CLOCK_BARLOW: &str = "clock-barlow-condensed";
pub const FAMILY_CLOCK_DMSERIF: &str = "clock-dm-serif";
pub const FAMILY_CLOCK_BEBAS: &str = "clock-bebas";

const CLOCK_FAMILIES: [&str; 12] = [
    FAMILY_CLOCK_MONOLIGHT,
    FAMILY_CLOCK_MONO,
    FAMILY_CLOCK_SANS,
    FAMILY_CLOCK_SANSBOLD,
    FAMILY_CLOCK_SEGOE_LIGHT,
    FAMILY_CLOCK_SEGOE_SEMIBOLD,
    FAMILY_CLOCK_CONSOLAS,
    FAMILY_CLOCK_GEORGIA,
    FAMILY_CLOCK_IMPACT,
    FAMILY_CLOCK_BARLOW,
    FAMILY_CLOCK_DMSERIF,
    FAMILY_CLOCK_BEBAS,
];

const SYSTEM_FACES: [(&str, &str); 5] = [
    ("segoe-light", "segoeuil.ttf"),
    ("segoe-semibold", "seguisb.ttf"),
    ("consolas", "consola.ttf"),
    ("georgia", "georgia.ttf"),
    ("impact", "impact.ttf"),
];

const CJK_FACES: [(&str, &str); 3] = [
    ("cjk-zh", "msyh.ttc"),
    ("cjk-ja-yu", "YuGothM.ttc"),
    ("cjk-ja-meiryo", "meiryo.ttc"),
];

pub fn install_fonts(ctx: &egui::Context, include_cjk: bool) {
    ctx.set_fonts(font_definitions(&system_fonts_dir(), include_cjk));
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF
    )
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(is_cjk)
}

/// Whether the UI can show CJK text right now: a CJK interface language or
/// a custom time format with CJK literals.
pub fn needs_cjk(language: Language, time_format: &str) -> bool {
    matches!(language, Language::Zh | Language::Ja) || has_cjk(time_format)
}

fn system_fonts_dir() -> PathBuf {
    let root = std::env::var_os("WINDIR")
        .or_else(|| std::env::var_os("SystemRoot"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    root.join("Fonts")
}

/// Reads the system faces this build knows about. Missing files are skipped, never fatal.
pub fn load_system_fonts(fonts_dir: &Path) -> Vec<(&'static str, Vec<u8>)> {
    let mut loaded = Vec::new();
    for (name, file) in SYSTEM_FACES {
        let Ok(bytes) = std::fs::read(fonts_dir.join(file)) else {
            continue;
        };
        if bytes.len() > 12 {
            loaded.push((name, bytes));
        }
    }
    loaded
}

fn load_cjk_fonts(fonts_dir: &Path) -> Vec<(&'static str, Vec<u8>)> {
    let mut loaded = Vec::new();
    for (name, file) in CJK_FACES {
        let Ok(bytes) = std::fs::read(fonts_dir.join(file)) else {
            continue;
        };
        if ttc_face_count(&bytes).is_some_and(|count| count > 0) {
            loaded.push((name, bytes));
        }
    }
    loaded
}

/// Face 0 is the document face of every Windows collection we load (YaHei, Yu Gothic, Meiryo).
fn ttc_face_count(bytes: &[u8]) -> Option<u32> {
    if bytes.len() < 16 || &bytes[0..4] != b"ttcf" {
        return None;
    }
    let count = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    (count > 0).then_some(count)
}

/// Builds the complete font table. Kept pure so the empty-directory fallback can be tested.
pub fn font_definitions(fonts_dir: &Path, include_cjk: bool) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();

    let bundled: [(&str, &'static [u8]); 7] = [
        ("inter", include_bytes!("../assets/fonts/Inter-Regular.ttf")),
        (
            "inter-semibold",
            include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
        ),
        (
            "jbm",
            include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
        ),
        (
            "jbm-light",
            include_bytes!("../assets/fonts/JetBrainsMono-Light.ttf"),
        ),
        (
            "barlow",
            include_bytes!("../assets/fonts/BarlowCondensed-Regular.ttf"),
        ),
        (
            "dmserif",
            include_bytes!("../assets/fonts/DMSerifDisplay-Regular.ttf"),
        ),
        (
            "bebas",
            include_bytes!("../assets/fonts/BebasNeue-Regular.ttf"),
        ),
    ];
    for (name, bytes) in bundled {
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(egui::FontData::from_static(bytes)),
        );
    }

    let mut system_names: Vec<&'static str> = Vec::new();
    for (name, bytes) in load_system_fonts(fonts_dir) {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
        system_names.push(name);
    }

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "jbm".to_owned());

    let pick = |system: &'static str, fallback: &'static str| -> &'static str {
        if system_names.contains(&system) {
            system
        } else {
            fallback
        }
    };

    let clock_families: [(&str, &'static str); 12] = [
        (FAMILY_CLOCK_MONOLIGHT, "jbm-light"),
        (FAMILY_CLOCK_MONO, "jbm"),
        (FAMILY_CLOCK_SANS, "inter"),
        (FAMILY_CLOCK_SANSBOLD, "inter-semibold"),
        (FAMILY_CLOCK_SEGOE_LIGHT, pick("segoe-light", "inter")),
        (
            FAMILY_CLOCK_SEGOE_SEMIBOLD,
            pick("segoe-semibold", "inter-semibold"),
        ),
        (FAMILY_CLOCK_CONSOLAS, pick("consolas", "jbm")),
        (FAMILY_CLOCK_GEORGIA, pick("georgia", "dmserif")),
        (FAMILY_CLOCK_IMPACT, pick("impact", "bebas")),
        (FAMILY_CLOCK_BARLOW, "barlow"),
        (FAMILY_CLOCK_DMSERIF, "dmserif"),
        (FAMILY_CLOCK_BEBAS, "bebas"),
    ];
    for (family, primary) in clock_families {
        fonts
            .families
            .insert(FontFamily::Name(family.into()), vec![primary.to_owned()]);
    }
    fonts.families.insert(
        FontFamily::Name(FAMILY_HEADING.into()),
        vec!["inter-semibold".to_owned()],
    );

    if include_cjk {
        let mut cjk_names: Vec<String> = Vec::new();
        for (name, bytes) in load_cjk_fonts(fonts_dir) {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            cjk_names.push(name.to_owned());
        }
        for name in cjk_names {
            for family in [
                FontFamily::Proportional,
                FontFamily::Monospace,
                FontFamily::Name(FAMILY_HEADING.into()),
            ]
            .into_iter()
            .chain(CLOCK_FAMILIES.map(|family| FontFamily::Name(family.into())))
            {
                fonts.families.entry(family).or_default().push(name.clone());
            }
        }
    }

    fonts
}

pub fn heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY_HEADING.into()))
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn hairline(alpha: u8) -> Stroke {
    Stroke::new(1.0_f32, Color32::from_white_alpha(alpha))
}

/// Builds the theme for a given accent/text colour pair.
pub fn style(accent: Color32, text: Color32) -> egui::Style {
    let mut style = egui::Style::default();
    let mut visuals = egui::Visuals::dark();

    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = Color32::from_rgb(19, 21, 26);
    visuals.extreme_bg_color = Color32::from_rgb(12, 13, 17);
    visuals.faint_bg_color = Color32::from_white_alpha(6);
    visuals.window_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(20));
    visuals.window_corner_radius = egui::CornerRadius::same(14);
    visuals.menu_corner_radius = egui::CornerRadius::same(10);
    visuals.override_text_color = Some(text);

    visuals.selection.bg_fill = accent.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0_f32, accent);

    let widget = |fill: Color32, weak: Color32, fg: Color32| egui::style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: weak,
        bg_stroke: Stroke::NONE,
        corner_radius: egui::CornerRadius::same(8),
        fg_stroke: Stroke::new(1.0_f32, fg),
        expansion: 0.0,
    };

    visuals.widgets.noninteractive = widget(
        Color32::TRANSPARENT,
        Color32::TRANSPARENT,
        text.gamma_multiply(0.75),
    );
    visuals.widgets.inactive = widget(
        Color32::from_white_alpha(28),
        Color32::from_white_alpha(14),
        text.gamma_multiply(0.85),
    );
    visuals.widgets.hovered = widget(
        Color32::from_white_alpha(38),
        accent.gamma_multiply(0.22),
        text,
    );
    visuals.widgets.active = widget(
        Color32::from_white_alpha(26),
        accent.gamma_multiply(0.38),
        text,
    );
    visuals.widgets.open = widget(
        Color32::from_white_alpha(18),
        accent.gamma_multiply(0.26),
        text,
    );

    style.visuals = visuals;

    style.text_styles = [
        (TextStyle::Small, body(11.0)),
        (TextStyle::Body, body(13.0)),
        (TextStyle::Button, body(13.0)),
        (TextStyle::Heading, heading(17.0)),
        (TextStyle::Monospace, mono(12.5)),
    ]
    .into();

    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.interact_size = egui::vec2(28.0, 24.0);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.window_margin = egui::Margin::same(12);
    style.spacing.slider_width = 108.0;
    style.spacing.indent = 14.0;

    style
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("timehud-fonts-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn empty_font_dir_still_registers_every_clock_family() {
        let dir = scratch("empty");
        assert!(load_system_fonts(&dir).is_empty());
        let fonts = font_definitions(&dir, false);
        for family in CLOCK_FAMILIES {
            let names = fonts
                .families
                .get(&FontFamily::Name(family.into()))
                .unwrap_or_else(|| panic!("{family} is not registered"));
            assert!(!names.is_empty(), "{family} has no face");
            for name in names {
                assert!(
                    fonts.font_data.contains_key(name),
                    "{family} points at missing font data {name}"
                );
            }
        }
        assert!(fonts
            .families
            .get(&FontFamily::Proportional)
            .is_some_and(|names| names.contains(&"inter".to_owned())));
        assert!(fonts
            .families
            .get(&FontFamily::Monospace)
            .is_some_and(|names| names.contains(&"jbm".to_owned())));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn needs_cjk_follows_language_and_format() {
        assert!(!needs_cjk(Language::En, ""));
        assert!(needs_cjk(Language::Zh, ""));
        assert!(needs_cjk(Language::Ja, ""));
        assert!(needs_cjk(Language::En, "%Y年%m月"));
        assert!(!needs_cjk(Language::Ru, "%H:%M"));
    }

    #[test]
    fn cjk_faces_are_opt_in() {
        let dir = system_fonts_dir();
        let lazy = font_definitions(&dir, false);
        assert!(
            !lazy.font_data.keys().any(|name| name.starts_with("cjk-")),
            "CJK data must not load when not requested"
        );
        assert!(
            !lazy
                .families
                .get(&FontFamily::Proportional)
                .is_some_and(|names| names.iter().any(|name| name.starts_with("cjk-"))),
            "lazy family list references a CJK face"
        );

        let expected = load_cjk_fonts(&dir);
        if expected.is_empty() {
            return;
        }
        let eager = font_definitions(&dir, true);
        for (name, _) in &expected {
            assert!(
                eager.font_data.contains_key(*name),
                "missing CJK face {name}"
            );
            assert!(
                eager
                    .families
                    .get(&FontFamily::Proportional)
                    .is_some_and(|names| names.iter().any(|face| face == name)),
                "{name} is not a proportional fallback"
            );
        }
    }

    #[test]
    fn cjk_ui_text_has_real_glyphs() {
        let defs = font_definitions(&system_fonts_dir(), true);
        let fonts = egui::text::Fonts::new(
            1.0,
            4096,
            egui::epaint::AlphaFromCoverage::TwoCoverageMinusCoverageSq,
            defs,
        );
        let font = FontId::new(24.0, FontFamily::Proportional);
        assert!(fonts.has_glyphs(&font, "中文"), "Chinese glyphs are tofu");
        assert!(
            fonts.has_glyphs(&font, "日本語"),
            "Japanese glyphs are tofu"
        );
    }
}
