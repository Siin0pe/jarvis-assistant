//! The words the call rule reads around « Jarvis », French and English
//! together, case folded and without accents (`crate::words::fold`).
//!
//! The two languages share one list each: a transcript's language comes
//! from the recognizer, which can be wrong on a short phrase, and
//! no word of one list changes meaning in the other at the place the rule
//! reads it. The interjections and greetings were written against
//! Nemotron's transcripts on the reference machine; the English ones follow
//! the same roles.

/// Short words that may stand before the name at the head of a sentence:
/// « Euh, dis Jarvis… », « Hey Jarvis », « OK Jarvis ». Any spelling of
/// « oui » or « non » (`ShortAnswer`) counts too (« Ouais Jarvis »).
pub(super) const INTERJECTIONS: &[&str] = &[
    // French.
    "euh",
    "eh",
    "he",
    "hey",
    "ho",
    "oh",
    "ah",
    "bah",
    "ben",
    "bon",
    "alors",
    "oui",
    "non",
    "ok",
    "okay",
    "dis",
    "dites",
    "moi",
    "allo",
    "salut",
    "bonjour",
    "bonsoir",
    "coucou",
    "tiens",
    "ecoute",
    "pardon",
    "hm",
    "hmm",
    "mais",
    "et",
    "donc",
    "di",
    "dit",
    "oke",
    "okei",
    "okey",
    "voila",
    "allez",
    "bref",
    "attends",
    // English.
    "hi",
    "hello",
    "um",
    "uh",
    "er",
    "erm",
    "so",
    "well",
    "yes",
    "no",
    "yeah",
    "yep",
    "nope",
    "please",
    "excuse",
    "me",
    "sorry",
    "say",
    "listen",
    "and",
    "but",
    "right",
    "alright",
    "yo",
    "good",
    "morning",
    "evening",
    "afternoon",
];

/// Greetings that are themselves what the user says to Jarvis when nothing
/// follows the name: « Bonjour Jarvis. » greets him. A « oui » or « non »
/// (`ShortAnswer`) counts the same way: « Oui Jarvis. » answers a card or a
/// question of Jarvis. Not « OK »: « OK Jarvis » is a wake phrase, the
/// request comes next.
pub(super) const GREETINGS: &[&str] = &[
    "bonjour", "bonsoir", "salut", "coucou", "hi", "hello", "good", "morning", "evening",
];
