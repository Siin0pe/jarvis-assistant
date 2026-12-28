//! Linux and macOS: Jarvis has a stderr, and `main` prints the error there.

use jarvis_protocol::Lang;

/// Does nothing: `main` prints `error` to stderr.
pub fn show_start_failure(_error: &anyhow::Error) {}

/// The language the system's locale names: the first non-empty of
/// `LC_ALL`, `LC_MESSAGES` and `LANG`, French for a French locale and
/// English otherwise, the fallback.
pub fn system_language() -> Lang {
    for name in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(locale) = std::env::var(name)
            && !locale.is_empty()
        {
            return locale_language(&locale);
        }
    }
    Lang::En
}

/// The language of a POSIX locale (`fr_FR.UTF-8`).
fn locale_language(locale: &str) -> Lang {
    let language = locale
        .split(['.', '@'])
        .next()
        .unwrap_or("")
        .split(['_', '-'])
        .next()
        .unwrap_or("");
    if language.eq_ignore_ascii_case("fr") {
        Lang::Fr
    } else {
        Lang::En
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_french_locale_asks_for_french_and_any_other_for_english() {
        assert_eq!(locale_language("fr_FR.UTF-8"), Lang::Fr);
        assert_eq!(locale_language("fr_CA"), Lang::Fr);
        assert_eq!(locale_language("fr"), Lang::Fr);
        assert_eq!(locale_language("en_US.UTF-8"), Lang::En);
        assert_eq!(locale_language("de_DE.UTF-8"), Lang::En);
        assert_eq!(locale_language("C"), Lang::En);
    }
}
