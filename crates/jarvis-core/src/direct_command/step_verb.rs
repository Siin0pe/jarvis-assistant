//! The verbs of the steps a card asks about, as the user says them back
//! with their « oui »: « oui, supprime-le », « euh, oui, annule ». The
//! card compares the verb with its own steps (ADR-0157). The forms and
//! phrases of each language live in its module (`fr.rs`, `en.rs`).

use std::sync::LazyLock;

use super::step::Phrases;
pub use super::step::StepVerb;
use super::{en, fr};

impl StepVerb {
    /// Whether a question that starts with `word`, folded, asks for this:
    /// « annuler » (un rappel), « cancel » (a reminder).
    pub(crate) fn starts(self, word: &str) -> bool {
        [fr::forms(self), en::forms(self)]
            .into_iter()
            .any(|forms| forms.infinitives.contains(&word) || forms.imperatives.contains(&word))
    }
}

/// The phrases of every verb, put together once.
pub(super) static PHRASES: LazyLock<Vec<Phrases>> =
    LazyLock::new(|| StepVerb::ALL.map(phrases).into());

fn phrases(verb: StepVerb) -> Phrases {
    let mut phrases = fr::phrases(verb);
    let en = en::phrases(verb);
    phrases.alone.extend(en.alone);
    phrases.beside.extend(en.beside);
    phrases
}

/// What refuses a step by its verb: « ne le supprime pas », « supprime
/// pas », "don't delete it".
pub(super) fn negated() -> impl Iterator<Item = Vec<String>> {
    fr::negated().chain(en::negated())
}

/// Every way to say `verb` and nothing else: « annule », « annule-le ».
pub(super) fn said_alone(verb: StepVerb) -> Vec<Vec<String>> {
    let phrases = phrases(verb);
    phrases.alone.into_iter().chain(phrases.beside).collect()
}
