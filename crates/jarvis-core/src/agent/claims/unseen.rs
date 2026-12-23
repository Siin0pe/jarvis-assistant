//! « Je ne vois pas d'écran »: an answer that says it does not see the
//! screen, when a tool looks at it.

use super::words::{starts_a_word, subordinate};

/// How an answer says it does not see something.
const NOT_SEEN: &[&str] = &["je ne vois ", "i don't see ", "i do not see "];

/// The words that make it the screen: « je ne vois pas de problème » refuses
/// nothing.
const ON_SCREEN: &[&str] = &["écran", "affiché", "screen"];

/// Whether `sentence`, normalized, says the screen is not seen: « Je ne vois
/// rien à l'écran », « Je ne vois pas ce qui est affiché ».
pub(super) fn claimed(sentence: &str) -> bool {
    NOT_SEEN.iter().any(|lead| {
        sentence.match_indices(lead).any(|(at, _)| {
            starts_a_word(sentence, at)
                && !subordinate(&sentence[..at])
                && ON_SCREEN
                    .iter()
                    .any(|word| sentence[at + lead.len()..].contains(word))
        })
    })
}

/// Whether `text`, normalized, the start of an answer, may still say so.
pub(super) fn could_begin(text: &str) -> bool {
    NOT_SEEN
        .iter()
        .any(|lead| lead.starts_with(text) || text.starts_with(lead))
}
