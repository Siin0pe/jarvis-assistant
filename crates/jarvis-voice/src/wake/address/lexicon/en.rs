//! English words the call rule reads around « Jarvis ».

/// Short words that may stand before the name at the head of a sentence:
/// « Hey Jarvis », « OK Jarvis ».
pub(super) const INTERJECTIONS: &[&str] = &[
    "hey",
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
/// follows the name: « Hello Jarvis. » greets him.
pub(super) const GREETINGS: &[&str] = &["hi", "hello", "good", "morning", "evening"];
