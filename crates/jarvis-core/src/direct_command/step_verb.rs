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

/// `words` of every language's list, French then English.
fn all<'a>(fr: &'a [&'a str], en: &'a [&'a str]) -> impl Iterator<Item = &'a str> {
    fr.iter().chain(en).copied()
}

/// The words of `pattern` with `verb` in its place.
fn filled(pattern: &str, verb: &str) -> Vec<String> {
    pattern
        .replace("{}", verb)
        .split(' ')
        .map(str::to_owned)
        .collect()
}

/// The verbs, objects and patterns of the languages combine: a transcript may
/// mix them (« delete ça », « supprime it »).
fn phrases(verb: StepVerb) -> Phrases {
    let (french, english) = (fr::forms(verb), en::forms(verb));
    let mut alone = Vec::new();
    let mut beside = Vec::new();
    for imperative in all(french.imperatives, english.imperatives) {
        beside.push(filled("{}", imperative));
        for object in all(fr::OBJECTS, en::OBJECTS) {
            beside.push(filled(&format!("{{}} {object}"), imperative));
        }
    }
    for infinitive in all(french.infinitives, english.infinitives) {
        for pattern in all(fr::ALONE, en::ALONE) {
            alone.push(filled(pattern, infinitive));
        }
    }
    if verb == StepVerb::Cancel {
        beside.append(&mut alone);
    }
    Phrases {
        verb,
        alone,
        beside,
    }
}

/// What refuses a step by its verb: « ne le supprime pas », « supprime
/// pas », "don't delete it".
pub(super) fn negated() -> impl Iterator<Item = Vec<String>> {
    StepVerb::ALL
        .into_iter()
        .flat_map(|verb| all(fr::forms(verb).imperatives, en::forms(verb).imperatives))
        .flat_map(|verb| all(fr::NEGATED, en::NEGATED).map(move |pattern| filled(pattern, verb)))
}

/// Every way to say `verb` and nothing else: « annule », « annule-le ».
pub(super) fn said_alone(verb: StepVerb) -> Vec<Vec<String>> {
    let phrases = phrases(verb);
    phrases.alone.into_iter().chain(phrases.beside).collect()
}
