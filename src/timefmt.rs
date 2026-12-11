//! Time formatting helpers: format strings and UTC offsets.

use chrono::format::{Item, StrftimeItems};
use chrono::{DateTime, Duration, Local, Locale, Offset, TimeZone, Utc};

use crate::i18n::Language;

pub fn locale_of(language: Language) -> Locale {
    match language {
        Language::En => Locale::en_US,
        Language::Ru => Locale::ru_RU,
        Language::De => Locale::de_DE,
        Language::Es => Locale::es_ES,
        Language::Fr => Locale::fr_FR,
        Language::It => Locale::it_IT,
        Language::Pt => Locale::pt_BR,
        Language::Pl => Locale::pl_PL,
        Language::Uk => Locale::uk_UA,
        Language::Tr => Locale::tr_TR,
        Language::Zh => Locale::zh_CN,
        Language::Ja => Locale::ja_JP,
    }
}

/// Applies a clock offset from network synchronisation to a UTC instant.
pub fn now_utc_at(base: DateTime<Utc>, offset_ms: i64) -> DateTime<Utc> {
    base + Duration::milliseconds(offset_ms)
}

/// Current UTC time with an optional clock offset from network synchronisation.
pub fn now_utc(offset_ms: i64) -> DateTime<Utc> {
    now_utc_at(Utc::now(), offset_ms)
}

fn format_is_valid(fmt: &str) -> bool {
    !StrftimeItems::new(fmt).any(|item| matches!(item, Item::Error))
}

pub fn local(dt: &DateTime<Utc>) -> DateTime<Local> {
    dt.with_timezone(&Local)
}

/// Formats without ever panicking on a bad user-supplied format string, with
/// month and weekday names in the interface language.
pub fn safe_format_localized<Tz2>(dt: &DateTime<Tz2>, fmt: &str, language: Language) -> String
where
    Tz2: TimeZone,
    Tz2::Offset: std::fmt::Display,
{
    if !format_is_valid(fmt) {
        return "\u{2014}".to_owned();
    }
    let mut out = String::new();
    use std::fmt::Write;
    if write!(out, "{}", dt.format_localized(fmt, locale_of(language))).is_err() {
        return "\u{2014}".to_owned();
    }
    out
}

/// True when `minutes` is a whole UTC offset the main-clock picker offers.
pub fn offset_valid(minutes: i32) -> bool {
    (-720..=840).contains(&minutes) && minutes % 15 == 0
}

/// Formats the main clock in a fixed UTC offset, or in the PC zone when the
/// offset is absent or invalid.
pub fn format_clock(
    dt: &DateTime<Utc>,
    offset_min: Option<i32>,
    fmt: &str,
    language: Language,
) -> String {
    if let Some(offset) = offset_min
        .filter(|minutes| offset_valid(*minutes))
        .and_then(|minutes| minutes.checked_mul(60))
        .and_then(chrono::FixedOffset::east_opt)
    {
        return safe_format_localized(&dt.with_timezone(&offset), fmt, language);
    }
    safe_format_localized(&local(dt), fmt, language)
}

/// `UTC`, `UTC+03`, `UTC-05`, or `UTC+05:30` for an offset in minutes.
pub fn offset_label_from_minutes(minutes: i32) -> String {
    if minutes == 0 {
        return "UTC".to_owned();
    }
    let sign = if minutes < 0 { '-' } else { '+' };
    let abs = minutes.unsigned_abs();
    if abs % 60 == 0 {
        format!("UTC{sign}{:02}", abs / 60)
    } else {
        format!("UTC{sign}{:02}:{:02}", abs / 60, abs % 60)
    }
}

/// Label for the PC's current offset at `dt`.
pub fn local_offset_label(dt: &DateTime<Utc>) -> String {
    offset_label_from_minutes(local(dt).offset().fix().local_minus_utc() / 60)
}

/// Fixed offsets offered by the main-clock picker: whole hours from UTC-12 to
/// UTC+14 plus the common half-hour zones.
pub const OFFSET_CHOICES: &[i32] = &[
    -720, -660, -600, -540, -480, -420, -360, -300, -240, -180, -120, -60, 0, 60, 120, 180, 240,
    300, 360, 420, 480, 540, 600, 660, 720, 780, 840, 330, 570,
];

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn now_utc_at_applies_positive_and_negative_offsets() {
        let base = Utc.with_ymd_and_hms(2024, 1, 2, 0, 0, 0).unwrap();
        assert_eq!(
            now_utc_at(base, 1500),
            Utc.with_ymd_and_hms(2024, 1, 2, 0, 0, 1).unwrap() + Duration::milliseconds(500)
        );
        assert_eq!(
            now_utc_at(base, -1500),
            Utc.with_ymd_and_hms(2024, 1, 1, 23, 59, 58).unwrap() + Duration::milliseconds(500)
        );
    }

    #[test]
    fn now_utc_at_with_zero_offset_is_the_utc_timestamp() {
        let base = Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5).unwrap();
        let shifted = now_utc_at(base, 0);
        assert_eq!(shifted, base);
        assert_eq!(shifted.timestamp(), 1_704_164_645);
        assert_eq!(shifted.timestamp_millis(), base.timestamp_millis());
    }

    #[test]
    fn format_clock_covers_24h_and_12h_layouts() {
        let base = Utc.with_ymd_and_hms(2024, 1, 2, 15, 4, 5).unwrap();
        assert_eq!(
            format_clock(&base, Some(0), "%H:%M:%S", Language::En),
            "15:04:05"
        );
        assert_eq!(
            format_clock(&base, Some(0), "%I:%M:%S %p", Language::En),
            "03:04:05 PM"
        );
    }

    #[test]
    fn localized_date_uses_the_interface_language() {
        let base = Utc.with_ymd_and_hms(2024, 1, 2, 12, 0, 0).unwrap();
        let english = safe_format_localized(&base, "%A, %d %B", Language::En);
        let russian = safe_format_localized(&base, "%A, %d %B", Language::Ru);
        assert!(english.contains("Tuesday"), "{english}");
        assert!(english.contains("January"), "{english}");
        assert!(
            russian.contains("\u{044f}\u{043d}\u{0432}\u{0430}\u{0440}\u{044f}"),
            "{russian}"
        );
        assert_ne!(english, russian);
    }

    #[test]
    fn localized_format_falls_back_on_an_invalid_code() {
        let base = Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5).unwrap();
        assert_eq!(safe_format_localized(&base, "%Q", Language::Ru), "\u{2014}");
        assert_eq!(
            format_clock(&base, Some(180), "%Q", Language::En),
            "\u{2014}"
        );
    }

    #[test]
    fn format_clock_applies_fixed_offsets() {
        let base = Utc.with_ymd_and_hms(2024, 1, 2, 0, 0, 0).unwrap();
        assert_eq!(
            format_clock(&base, Some(180), "%H:%M", Language::En),
            "03:00"
        );
        assert_eq!(
            format_clock(&base, Some(-300), "%H:%M", Language::En),
            "19:00"
        );
        assert_eq!(
            format_clock(&base, Some(330), "%H:%M", Language::En),
            "05:30"
        );
        assert_eq!(
            format_clock(&base, None, "%H:%M", Language::En),
            safe_format_localized(&local(&base), "%H:%M", Language::En)
        );
    }

    #[test]
    fn format_clock_falls_back_for_invalid_offsets() {
        let base = Utc.with_ymd_and_hms(2024, 1, 2, 0, 0, 0).unwrap();
        let local_text = safe_format_localized(&local(&base), "%H:%M", Language::En);
        for invalid in [2000, 900, 901, -900, i32::MAX] {
            assert_eq!(
                format_clock(&base, Some(invalid), "%H:%M", Language::En),
                local_text,
                "offset {invalid}"
            );
        }
    }

    #[test]
    fn offset_labels_match_the_picker_format() {
        assert_eq!(offset_label_from_minutes(180), "UTC+03");
        assert_eq!(offset_label_from_minutes(330), "UTC+05:30");
        assert_eq!(offset_label_from_minutes(0), "UTC");
        assert_eq!(offset_label_from_minutes(-300), "UTC-05");
    }

    #[test]
    fn offset_choices_cover_hours_and_common_half_hours() {
        assert!(OFFSET_CHOICES.contains(&-720));
        assert!(OFFSET_CHOICES.contains(&840));
        assert!(OFFSET_CHOICES.contains(&60));
        assert!(OFFSET_CHOICES.contains(&120));
        assert!(OFFSET_CHOICES.contains(&180));
        assert!(OFFSET_CHOICES.contains(&330));
        assert!(OFFSET_CHOICES.contains(&570));
        assert!(OFFSET_CHOICES.iter().all(|minutes| offset_valid(*minutes)));
        assert_eq!(OFFSET_CHOICES.len(), 29);
    }

    #[test]
    fn offset_valid_rejects_outliers() {
        assert!(offset_valid(-720));
        assert!(offset_valid(840));
        assert!(offset_valid(0));
        assert!(!offset_valid(-721));
        assert!(!offset_valid(845));
        assert!(!offset_valid(901));
        assert!(!offset_valid(2000));
    }
}
