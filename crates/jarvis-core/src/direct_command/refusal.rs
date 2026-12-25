//! The refusals of a card that are none without one: « annule » or
//! « laisse tomber » is a request, or the end of the exchange, when no card
//! is open. Over an open card, they answer it (ADR-0157).

use super::StepVerb;

/// How a short utterance that accepts nothing answers the open card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// « non, laisse », « laisse tomber », « ne le supprime pas ».
    Plain,
    /// A step's verb, and nothing that accepts or refuses beside it:
    /// « annule », « supprime-le ». Over a card that asks for that step, it
    /// may as well accept; over any other, « annule » alone refuses.
    Verb(StepVerb),
    /// « d'accord » alone: Jarvis's question ends with it, so it may be his
    /// voice heard back. It decides nothing, whatever the card asks.
    Unsure,
}

/// What agrees to no card by itself ([`Refusal::Unsure`]).
pub(crate) const UNSURE: &[&str] = &["d'accord", "ok", "okay", "all right", "alright"];

/// What refuses a card whatever it asks, beside « non ».
pub(super) const REFUSES: &[&str] = &[
    "laisse",
    "laisse ça",
    "laisse-le",
    "laisse-la",
    "laisse-les",
    "laisse tomber",
    "oublie",
    "oublie ça",
    "surtout pas",
    "pas maintenant",
    "pas ça",
    "ne fais pas ça",
    "fais pas ça",
    "ne le fais pas",
    "never mind",
    "forget it",
    "leave it",
    "not now",
    "don't",
    "don't do it",
];

/// What changes no refusal beside it, with what a « non » may be said with.
pub(super) const NEUTRAL: &[&str] = &[
    "mais",
    "en fait",
    "finalement",
    "attends",
    "bon",
    "ah",
    "oh",
    "s'il te plaît",
    "but",
    "actually",
    "wait",
    "please",
];
