//! Language selection (English / German).
//!
//! The language is chosen once at startup from the operating system locale:
//! German locales (`de`, `de-DE`, `de_AT.UTF-8`, …) select German, everything
//! else falls back to English. `SOLIX_LANG=de|en` overrides the detection.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    German,
}

impl Language {
    /// Maps a locale identifier (BCP 47 or POSIX style) to a supported language.
    pub fn from_locale(locale: &str) -> Self {
        let primary = locale.trim().split(['-', '_', '.', '@']).next().unwrap_or_default().to_ascii_lowercase();
        if primary == "de" { Self::German } else { Self::English }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::German => "de",
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_language(language: Language) {
    CURRENT.store(language as u8, Ordering::Relaxed);
}

pub fn language() -> Language {
    if CURRENT.load(Ordering::Relaxed) == Language::German as u8 { Language::German } else { Language::English }
}

pub fn is_german() -> bool {
    language() == Language::German
}

/// Detects the language from `SOLIX_LANG`, the given platform locale (e.g. from
/// Android's `Locale.getDefault()`) or the operating system, then activates it.
pub fn init(platform_locale: Option<String>) -> Language {
    let locale = std::env::var("SOLIX_LANG")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or(platform_locale)
        .or_else(sys_locale::get_locale);
    let language = locale.as_deref().map_or(Language::English, Language::from_locale);
    set_language(language);
    language
}

/// Picks the English or German variant of a text.
pub fn t<'a>(en: &'a str, de: &'a str) -> &'a str {
    if is_german() { de } else { en }
}

/// Like [`t`], but with `format!` arguments: `tr!("{n} items", "{n} Einträge")`.
#[macro_export]
macro_rules! tr {
    ($en:literal, $de:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::is_german() { format!($de $(, $arg)*) } else { format!($en $(, $arg)*) }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_mapping() {
        for german in ["de", "de-DE", "de_AT.UTF-8", "DE-ch", "de@euro"] {
            assert_eq!(Language::from_locale(german), Language::German, "{german}");
        }
        for english in ["en-US", "en_GB.UTF-8", "fr-FR", "C", "POSIX", "", "es"] {
            assert_eq!(Language::from_locale(english), Language::English, "{english}");
        }
    }
}
