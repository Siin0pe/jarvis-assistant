//! French words that open a sentence taking the last request back.

/// The words that open a sentence that takes the last request back, without
/// accents, beside the ones that cut Jarvis.
pub(super) const TAKES_BACK: &[&str] = &[
    "arretez",
    "non",
    "nan",
    "laisse",
    "attends",
    "plutot",
    "pardon",
    "enfin",
    "finalement",
    "annule",
    "oublie",
];

/// Sounds of someone who hesitates before them.
pub(super) const SOUNDS: &[&str] = &["e", "ah", "oh", "mais"];

/// Whether `words`, after the sounds, take the last request back in French.
pub(super) fn takes_back(words: &[&str]) -> bool {
    let Some(&first) = words.first() else {
        return false;
    };
    TAKES_BACK.contains(&first) || (first == "en" && words.get(1) == Some(&"fait"))
}
