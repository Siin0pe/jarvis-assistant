//! How the claim rules read an answer's words: a leaf both `claims.rs` and
//! `mail.rs` import.

use super::phrases::{AUXILIARY_ADVERBS, OWN_THINGS, SUBORDINATORS};

/// `text` lowercase, with straight apostrophes and no optional adverb.
pub(in crate::agent) fn normalize(text: &str) -> String {
    let mut text = text
        .to_lowercase()
        .replace(['\u{2019}', '\u{2018}', '\u{2bc}'], "'");
    for &(with_adverb, bare) in AUXILIARY_ADVERBS.iter() {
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

/// Whether `phrase` is in `sentence` as whole words.
pub(super) fn whole(sentence: &str, phrase: &str) -> bool {
    sentence.match_indices(phrase).any(|(at, _)| {
        starts_a_word(sentence, at)
            && (phrase.ends_with('\'')
                || !sentence[at + phrase.len()..].starts_with(char::is_alphanumeric))
    })
}

/// Whether `noun` is a thing Jarvis acts on, singular or plural.
pub(super) fn own_thing(noun: &str) -> bool {
    OWN_THINGS
        .iter()
        .any(|thing| noun == *thing || noun.strip_suffix(['s', 'x']) == Some(*thing))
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
