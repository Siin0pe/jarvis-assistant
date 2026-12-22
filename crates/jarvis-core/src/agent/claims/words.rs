//! How the claim rules read an answer's words: a leaf both `claims.rs` and
//! `mail.rs` import.

use super::phrases::AUXILIARY_ADVERBS;

/// `text` lowercase, with straight apostrophes and no optional adverb.
pub(super) fn normalize(text: &str) -> String {
    let mut text = text
        .to_lowercase()
        .replace(['\u{2019}', '\u{2018}', '\u{2bc}'], "'");
    for &(with_adverb, bare) in AUXILIARY_ADVERBS {
        if text.contains(with_adverb) {
            text = text.replace(with_adverb, bare);
        }
    }
    text
}

/// Whether the text at `at` starts a word.
pub(super) fn starts_a_word(sentence: &str, at: usize) -> bool {
    !sentence[..at]
        .chars()
        .next_back()
        .is_some_and(char::is_alphanumeric)
}
