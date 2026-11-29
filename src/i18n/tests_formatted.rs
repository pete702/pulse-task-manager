//! Formatted string tests for PULSE i18n.

use crate::i18n::{self, set_lang, Key, Lang};

#[test]
fn test_formatted_strings_en() {
    set_lang(Lang::En);
    assert_eq!(i18n::system_cache_subtitle(13.4), "OS Reserve * 13.4% of RAM");
    assert_eq!(
        i18n::os_activity(181, 4318, 123_721),
        "181 processes | 4318 threads | 123721 handles"
    );
    assert_eq!(Key::OsActivityTitle.t(), "OS Activity");
}

#[test]
fn test_formatted_strings_have_no_placeholders() {
    set_lang(Lang::En);
    let text = format!("{} {}", i18n::system_cache_subtitle(10.0), i18n::os_activity(5, 6, 7));
    assert!(!text.contains("{}"), "unformatted template leaked: {text}");
    assert!(!text.contains("{:"), "unformatted template leaked: {text}");
}

#[test]
fn clamped_formatters_never_emit_nan() {
    assert_eq!(i18n::system_cache_subtitle(f64::NAN), "OS Reserve * 0.0% of RAM");
    assert_eq!(i18n::system_cache_subtitle(-5.0), "OS Reserve * 0.0% of RAM");
    assert_eq!(i18n::system_cache_subtitle(250.0), "OS Reserve * 100.0% of RAM");
}
