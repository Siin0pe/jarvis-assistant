//! Linux and macOS: Jarvis has a stderr, and `main` prints the error there.

use jarvis_protocol::Lang;

/// Does nothing: `main` prints `error` to stderr.
pub fn show_start_failure(_error: &anyhow::Error) {}

/// The language the system's locale names: the first non-empty of
/// `LC_ALL`, `LC_MESSAGES` and `LANG`, French for a French locale and
/// English otherwise; `None` when none is set.
pub(super) fn system_locale() -> Option<Lang> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|locale| !locale.is_empty())
        .map(|locale| super::locale_language(&locale))
}
