//! The user's words made comparable.

/// Lowercases and straightens apostrophes so words match regardless of case.
pub(super) fn normalize(text: &str) -> String {
    text.to_lowercase()
        .replace(['\u{2019}', '\u{2018}', '\u{2bc}'], "'")
}
