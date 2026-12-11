//! Persistent configuration and on-disk layout.
//!
//! Portable builds keep everything next to the executable; installed builds
//! use `%APPDATA%\TimeHUD`. A build is portable when `timehud.portable` sits
//! beside the exe or when `TIMEHUD_PORTABLE=1` is set.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn is_portable() -> bool {
    if std::env::var("TIMEHUD_PORTABLE").as_deref() == Ok("1") {
        return true;
    }
    exe_dir().join("timehud.portable").exists()
}

pub fn data_dir() -> PathBuf {
    if is_portable() {
        return exe_dir();
    }
    match std::env::var("APPDATA") {
        Ok(base) => PathBuf::from(base).join("TimeHUD"),
        Err(_) => exe_dir(),
    }
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ClockFont {
    Monolight,
    Mono,
    Sans,
    Sansbold,
    SegoeLight,
    SegoeSemibold,
    Consolas,
    Georgia,
    Impact,
    BarlowCondensed,
    DmSerif,
    Bebas,
}

impl ClockFont {
    /// Every selectable face, in picker order. The first four keep the 1.1 order.
    pub const ALL: [ClockFont; 12] = [
        ClockFont::Monolight,
        ClockFont::Mono,
        ClockFont::Sans,
        ClockFont::Sansbold,
        ClockFont::SegoeLight,
        ClockFont::SegoeSemibold,
        ClockFont::Consolas,
        ClockFont::Georgia,
        ClockFont::Impact,
        ClockFont::BarlowCondensed,
        ClockFont::DmSerif,
        ClockFont::Bebas,
    ];

    /// Proper face name, shown untranslated in the picker.
    pub fn label(self) -> &'static str {
        match self {
            ClockFont::Monolight => "Mono Light",
            ClockFont::Mono => "Mono",
            ClockFont::Sans => "Sans",
            ClockFont::Sansbold => "Sans Bold",
            ClockFont::SegoeLight => "Segoe UI Light",
            ClockFont::SegoeSemibold => "Segoe UI Semibold",
            ClockFont::Consolas => "Consolas",
            ClockFont::Georgia => "Georgia",
            ClockFont::Impact => "Impact",
            ClockFont::BarlowCondensed => "Barlow Condensed",
            ClockFont::DmSerif => "DM Serif Display",
            ClockFont::Bebas => "Bebas Neue",
        }
    }

    /// Name of the egui font family that renders this face.
    pub fn family(self) -> &'static str {
        match self {
            ClockFont::Monolight => crate::theme::FAMILY_CLOCK_MONOLIGHT,
            ClockFont::Mono => crate::theme::FAMILY_CLOCK_MONO,
            ClockFont::Sans => crate::theme::FAMILY_CLOCK_SANS,
            ClockFont::Sansbold => crate::theme::FAMILY_CLOCK_SANSBOLD,
            ClockFont::SegoeLight => crate::theme::FAMILY_CLOCK_SEGOE_LIGHT,
            ClockFont::SegoeSemibold => crate::theme::FAMILY_CLOCK_SEGOE_SEMIBOLD,
            ClockFont::Consolas => crate::theme::FAMILY_CLOCK_CONSOLAS,
            ClockFont::Georgia => crate::theme::FAMILY_CLOCK_GEORGIA,
            ClockFont::Impact => crate::theme::FAMILY_CLOCK_IMPACT,
            ClockFont::BarlowCondensed => crate::theme::FAMILY_CLOCK_BARLOW,
            ClockFont::DmSerif => crate::theme::FAMILY_CLOCK_DMSERIF,
            ClockFont::Bebas => crate::theme::FAMILY_CLOCK_BEBAS,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChimeMode {
    Hour,
    Half,
    Quarter,
}

impl ChimeMode {
    /// How many strikes belong to a boundary at `minute`.
    pub fn strikes_at(self, minute: u32) -> u32 {
        match self {
            ChimeMode::Hour => u32::from(minute == 0),
            ChimeMode::Half => u32::from(minute == 0) + u32::from(minute == 30),
            ChimeMode::Quarter => u32::from(minute % 15 == 0),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct ChimeCfg {
    pub enabled: bool,
    pub mode: ChimeMode,
    pub volume: f32,
}

impl Default for ChimeCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: ChimeMode::Hour,
            volume: 0.6,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    // Clock face
    pub time_format: String,
    /// Fixed main-clock offset from UTC in minutes; `None` means System local.
    #[serde(default)]
    pub clock_offset_min: Option<i32>,
    pub clock_font: ClockFont,
    pub text_color: [u8; 3],
    pub accent_color: [u8; 3],
    pub dim_color: [u8; 3],

    // Window
    pub opacity: f32,
    pub always_on_top: bool,
    pub autostart: bool,
    pub pos: Option<[f32; 2]>,
    pub size: Option<[f32; 2]>,
    /// Internal migration marker: `None` until the card has been fitted once.
    #[serde(default)]
    pub layout_version: Option<u32>,

    // Interface
    pub language: crate::i18n::Language,

    // Extras
    pub chime: ChimeCfg,
    /// Countdown durations in seconds; empty until the user adds a timer.
    #[serde(default)]
    pub countdowns: Vec<u64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            time_format: "%H:%M:%S".to_owned(),
            clock_offset_min: None,
            clock_font: ClockFont::SegoeLight,
            text_color: [235, 238, 245],
            accent_color: [110, 190, 255],
            dim_color: [150, 158, 172],

            opacity: 1.0,
            always_on_top: true,
            autostart: false,
            pos: None,
            size: None,
            layout_version: None,

            language: crate::i18n::Language::detect(),

            chime: ChimeCfg::default(),
            countdowns: Vec::new(),
        }
    }
}

fn parse(text: &str) -> Option<Settings> {
    // Editors on Windows often prepend a byte order mark.
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

impl Settings {
    pub fn load() -> Self {
        let path = settings_path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        match parse(&text) {
            Some(settings) => settings,
            None => {
                let _ = std::fs::rename(&path, path.with_extension("json.bak"));
                Self::default()
            }
        }
    }

    pub fn save(&self) {
        let dir = data_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(settings_path(), text);
        }
    }

    pub fn text(&self) -> egui::Color32 {
        egui::Color32::from_rgb(self.text_color[0], self.text_color[1], self.text_color[2])
    }

    pub fn dim(&self) -> egui::Color32 {
        egui::Color32::from_rgb(self.dim_color[0], self.dim_color[1], self.dim_color[2])
    }

    pub fn tr(&self, key: crate::i18n::Key) -> &'static str {
        crate::i18n::t(self.language, key)
    }

    pub fn accent(&self) -> egui::Color32 {
        egui::Color32::from_rgb(
            self.accent_color[0],
            self.accent_color[1],
            self.accent_color[2],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_fonts_have_unique_families() {
        assert_eq!(ClockFont::ALL.len(), 12);
        let mut families = std::collections::BTreeSet::new();
        for font in ClockFont::ALL {
            assert!(
                families.insert(font.family()),
                "duplicate family {:?} for {:?}",
                font.family(),
                font
            );
        }
        assert_eq!(families.len(), 12);
    }

    #[test]
    fn defaults_round_trip_through_json() {
        let original = Settings::default();
        let text = serde_json::to_string_pretty(&original).unwrap();
        let restored: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(restored.time_format, original.time_format);
    }

    #[test]
    fn defaults_have_no_timers() {
        assert!(Settings::default().countdowns.is_empty());
    }

    #[test]
    fn autostart_defaults_to_off() {
        assert!(!Settings::default().autostart);
        let parsed = parse("{}").expect("an empty object must deserialize");
        assert!(!parsed.autostart);
    }

    #[test]
    fn timers_round_trip_through_json() {
        let original = Settings {
            countdowns: vec![60, 1500],
            ..Default::default()
        };
        let text = serde_json::to_string_pretty(&original).unwrap();
        let restored: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(restored.countdowns, vec![60, 1500]);
    }

    #[test]
    fn default_layout_version_is_none() {
        assert_eq!(Settings::default().layout_version, None);
    }

    #[test]
    fn json_without_layout_version_is_none() {
        let parsed = parse(r#"{"opacity":1.0}"#).expect("legacy JSON must deserialize");
        assert_eq!(parsed.opacity, 1.0);
        assert_eq!(parsed.layout_version, None);
    }

    #[test]
    fn default_clock_offset_is_system_local() {
        assert_eq!(Settings::default().clock_offset_min, None);
    }

    #[test]
    fn json_without_clock_offset_is_system_local() {
        let parsed = parse(r#"{"opacity":1.0}"#).expect("legacy JSON must deserialize");
        assert_eq!(parsed.clock_offset_min, None);
    }

    #[test]
    fn empty_object_yields_defaults() {
        let parsed = parse("{}").expect("an empty object must deserialize");
        assert_eq!(
            serde_json::to_value(&parsed).unwrap(),
            serde_json::to_value(Settings::default()).unwrap()
        );
    }

    #[test]
    fn legacy_v11_settings_load_without_reset() {
        let text = r#"{
            "time_format": "%I:%M %p",
            "date_format": "%A, %d %B",
            "show_date": true,
            "font_scale": 1.35,
            "clock_font": "sansbold",
            "text_color": [240, 240, 245],
            "accent_color": [100, 180, 255],
            "dim_color": [150, 158, 172],
            "opacity": 0.9,
            "panel_alpha": 0.62,
            "always_on_top": true,
            "click_through": false,
            "corner_radius": 18.0,
            "remember_position": true,
            "pos": [100.0, 200.0],
            "size": [420.0, 260.0],
            "language": "ru",
            "auto_size": false,
            "show_world": true,
            "show_swatch": true,
            "show_tools": true,
            "world": [
                {"label": "Berlin", "zone": "Europe/Berlin", "enabled": true},
                {"label": "Tokyo", "zone": "Asia/Tokyo", "enabled": false}
            ],
            "chime": {"enabled": true, "mode": "half", "volume": 0.55},
            "ntp": {"enabled": true, "server": "pool.ntp.org", "interval_min": 30},
            "countdown_secs": 600
        }"#;
        let parsed = parse(text).expect("a 1.1.0 settings file must still deserialize");
        assert_eq!(parsed.time_format, "%I:%M %p");
        assert_eq!(parsed.language, crate::i18n::Language::Ru);
        assert_eq!(parsed.clock_font, ClockFont::Sansbold);

        assert_eq!(parsed.size, Some([420.0, 260.0]));
        assert_eq!(parsed.layout_version, None);
        assert!(parsed.countdowns.is_empty());
    }

    #[test]
    fn unknown_keys_are_ignored() {
        let text = r#"{"time_format":"%H:%M","retired_setting":42}"#;
        let restored: Settings = serde_json::from_str(text).unwrap();
        assert_eq!(restored.time_format, "%H:%M");
    }

    #[test]
    fn byte_order_mark_is_tolerated() {
        let parsed =
            parse("\u{feff}{\"time_format\":\"%H:%M\"}").expect("BOM must not break parsing");
        assert_eq!(parsed.time_format, "%H:%M");
    }
}
