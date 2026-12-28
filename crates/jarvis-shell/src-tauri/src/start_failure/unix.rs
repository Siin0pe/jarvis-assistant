//! Linux and macOS: Jarvis has a stderr, and `main` prints the error there.

use jarvis_protocol::Lang;

/// Does nothing: `main` prints `error` to stderr.
pub fn show_start_failure(_error: &anyhow::Error) {}

/// The language the system's locale names: the first non-empty of
/// `LC_ALL`, `LC_MESSAGES` and `LANG`, French for a French locale and
/// English otherwise, the fallback.
pub(super) fn system_language() -> Lang {
    for name in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(locale) = std::env::var(name)
            && !locale.is_empty()
        {
            return super::locale_language(&locale);
        }
    }
    Lang::En
}
