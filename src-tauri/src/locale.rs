/// OS locale for the Rust side. Kept in its own module so the mapping can be
/// unit-tested without touching the registry or Win32.
pub fn detect_os_lang() -> String {
    map_locale(&os_locale_name().unwrap_or_default())
}

/// Map a BCP-47 / Windows locale tag to one of the shipped dictionaries.
pub fn map_locale(raw: &str) -> String {
    let raw = raw.to_ascii_lowercase();
    if raw.starts_with("zh") {
        "zh".into()
    } else if raw.starts_with("ru") {
        "ru".into()
    } else {
        "en".into()
    }
}

/// Normalise a language value coming from the UI before it is persisted.
///
/// Every value the UI can send must round-trip unchanged; only an empty value
/// falls back to the OS language. The previous two-way `== "en"` test in
/// save_settings collapsed every other choice (including 中文) into "ru", so a
/// user's pick never survived a restart.
pub fn normalize_lang(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return detect_os_lang();
    }
    // map_locale already maps zh* / ru* / everything-else correctly; trim first
    // because it compares prefixes and " zh " would not match.
    map_locale(trimmed)
}

/// `GetUserDefaultLocaleName` returns a BCP-47 tag such as `zh-Hans-CN`; it
/// lives in kernel32 and needs the `Win32_Globalization` feature.
fn os_locale_name() -> Option<String> {
    use windows::Win32::Globalization::GetUserDefaultLocaleName;
    let mut buf = [0u16; 85]; // LOCALE_NAME_MAX_LENGTH
    // SAFETY: `buf` is a valid writable buffer and we pass its exact length.
    let n = unsafe { GetUserDefaultLocaleName(&mut buf) };
    if n <= 1 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..(n as usize - 1)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_locale_is_readable_on_this_machine() {
        // Smoke test for the Win32 call itself: a bad buffer length or a
        // missing feature shows up here, not as "everything is English".
        let name = os_locale_name().expect("GetUserDefaultLocaleName returned nothing");
        assert!(name.len() >= 2, "implausible locale name: {name:?}");
        assert!(!name.contains('\u{0}'), "locale name not NUL-trimmed: {name:?}");
        assert!(
            ["zh", "ru", "en"].contains(&map_locale(&name).as_str()),
            "unmapped locale {name:?}"
        );
    }

    #[test]
    fn locale_maps_to_a_shipped_dictionary() {
        assert_eq!(map_locale("zh-CN"), "zh");
        assert_eq!(map_locale("zh-Hans-HK"), "zh");
        assert_eq!(map_locale("ru-RU"), "ru");
        assert_eq!(map_locale("en-GB"), "en");
        // Anything else falls back to English rather than silently Russian.
        assert_eq!(map_locale("de-DE"), "en");
        assert_eq!(map_locale(""), "en");
    }

    #[test]
    fn ui_language_choices_survive_persisting() {
        // Every value the switcher can send must round-trip; the old
        // `== "en" ? en : ru` clamp turned 中文 into "ru".
        for lang in ["zh", "en", "ru"] {
            assert_eq!(normalize_lang(lang), lang, "{lang} must round-trip");
            assert_eq!(normalize_lang(&lang.to_uppercase()), lang);
        }
        assert_eq!(normalize_lang("zh-CN"), "zh");
        assert_eq!(normalize_lang(" zh "), "zh");
        // An empty value means "no explicit choice" → follow the OS.
        let os = detect_os_lang();
        assert_eq!(normalize_lang(""), os);
        assert_eq!(normalize_lang("   "), os);
    }
}
