//! How the claim rules read an answer's words: a leaf `claims.rs` and its
//! children import.

use super::phrases::{AUXILIARY_ADVERBS, SENTENCE_LEADS, SUBORDINATORS};

/// `text` lowercase, with straight apostrophes and no optional adverb.
pub(in crate::agent) fn normalize(text: &str) -> String {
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
pub(in crate::agent) fn starts_a_word(sentence: &str, at: usize) -> bool {
    !sentence[..at]
        .chars()
        .next_back()
        .is_some_and(char::is_alphanumeric)
}

/// Whether `before`, the words before a claim, end with a subordinator.
pub(super) fn subordinate(before: &str) -> bool {
    let before = before.trim_end();
    SUBORDINATORS.iter().any(|word| {
        before
            .strip_suffix(word)
            .is_some_and(|rest| !rest.chars().next_back().is_some_and(char::is_alphanumeric))
    })
}

/// `sentence` without the word that may open it (« Voilà, le rappel… »).
pub(super) fn after_lead(sentence: &str) -> &str {
    SENTENCE_LEADS
        .iter()
        .find_map(|lead| sentence.strip_prefix(lead)?.strip_prefix(", "))
        .unwrap_or(sentence)
}
