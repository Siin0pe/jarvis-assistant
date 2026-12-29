//! The user's words made comparable.

use unicode_normalization::{UnicodeNormalization as _, char::is_combining_mark};

use super::{en, fr};
use crate::heard::heard;

heard! {
    /// Marks of half a day.
    pub(super) MERIDIEMS: &'static str;
}

/// Lowercases and straightens apostrophes so words match regardless of case.
pub(super) fn normalize(text: &str) -> String {
    text.to_lowercase()
        .replace(['\u{2019}', '\u{2018}', '\u{2bc}'], "'")
}

/// The words of a normalized text.
pub(super) fn split(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect()
}

/// `text` in lowercase and without accents: « Fevrier » is « février ».
pub(super) fn fold(text: &str) -> String {
    text.to_lowercase()
        .nfd()
        .filter(|letter| !is_combining_mark(*letter))
        .collect()
}
