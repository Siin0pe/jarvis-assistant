//! The refusals of a card that are none without one: « annule » or
//! « laisse tomber » is a request, or the end of the exchange, when no card
//! is open. Over an open card, they answer it (ADR-0157). Each language's
//! words live in its module (`fr.rs`, `en.rs`).

use super::step::StepVerb;
use super::{en, fr};

/// How a short utterance that accepts nothing answers the open card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// « non, laisse », « laisse tomber », « ne le supprime pas ».
    Plain,
    /// A step's verb, and nothing that refuses beside it: « annule »,
    /// « attends, supprime-le ». Over a card that asks for that step, it may
    /// as well accept; over any other, « annule » alone refuses.
    Verb(StepVerb),
    /// « d'accord, attends »: an agreement with a reserve. It decides
    /// nothing, whatever the card asks.
    Unsure,
}

/// What agrees to a card said by itself, in each language.
pub(super) fn agrees() -> impl Iterator<Item = &'static str> {
    fr::AGREES.iter().chain(en::AGREES).copied()
}

/// What refuses a card whatever it asks, beside « non ».
pub(super) fn refuses() -> impl Iterator<Item = &'static str> {
    fr::REFUSES.iter().chain(en::REFUSES).copied()
}

/// What changes no refusal beside it, with what a « non » may be said with.
pub(super) fn neutral() -> impl Iterator<Item = &'static str> {
    fr::NEUTRAL.iter().chain(en::NEUTRAL).copied()
}
