//! The refusals of a card that are none without one: « annule » or
//! « laisse tomber » is a request, or the end of the exchange, when no card
//! is open. Over an open card, they answer it (ADR-0130).

/// How a short utterance refuses the open card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// « non, laisse », « laisse tomber », « ne le supprime pas ».
    Plain,
    /// « annule », and nothing that refuses beside it: over a card that
    /// asks to cancel something, it may as well accept.
    Cancel,
}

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
