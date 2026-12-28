//! French words the call rule reads around « Jarvis ».

/// Short words that may stand before the name at the head of a sentence:
/// « Euh, dis Jarvis… ».
pub(super) const INTERJECTIONS: &[&str] = &[
    "euh", "eh", "he", "ho", "oh", "ah", "bah", "ben", "bon", "alors", "oui", "non", "ok", "okay",
    "dis", "dites", "moi", "allo", "salut", "bonjour", "bonsoir", "coucou", "tiens", "ecoute",
    "pardon", "hm", "hmm", "mais", "et", "donc", "di", "dit", "oke", "okei", "okey", "voila",
    "allez", "bref", "attends",
];

/// Greetings that are themselves what the user says to Jarvis when nothing
/// follows the name: « Bonjour Jarvis. » greets him.
pub(super) const GREETINGS: &[&str] = &["bonjour", "bonsoir", "salut", "coucou"];
