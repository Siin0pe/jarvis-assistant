//! « Je ne peux pas », « je ne vois pas d'écran » (JAR-486): an answer that
//! says it cannot, when a tool may do it. « Je ne vois pas d'image attachée »:
//! one that says no file came, when the request holds it or a tool opens it
//! (ADR-0126).

use super::phrases::{NOT_ATTACHED, NOT_SEEN, ON_SCREEN, REFUSALS, SUBORDINATORS};
use super::words::{after, is_one, may_start};

/// Whether `words`, a sentence, refuses what the user asked. « Je ne vois pas
/// de problème » and « si je ne peux pas » refuse nothing.
pub(super) fn claimed(words: &[&str]) -> bool {
    (0..words.len())
        .filter(|&at| {
            !words[..at]
                .last()
                .is_some_and(|before| is_one(before, &SUBORDINATORS))
        })
        .any(|at| {
            let words = &words[at..];
            after(words, &REFUSALS).is_some()
                || after(words, &NOT_SEEN).is_some_and(|unseen| {
                    unseen.iter().any(|word| is_one(word, &ON_SCREEN))
                        || after(unseen, &NOT_ATTACHED).is_some()
                })
        })
}

/// Whether `words`, the start of an answer cut in its last word, may still
/// refuse.
pub(super) fn could_begin(words: &[&str]) -> bool {
    REFUSALS
        .iter()
        .chain(NOT_SEEN.iter())
        .any(|phrase| may_start(words, phrase))
}
