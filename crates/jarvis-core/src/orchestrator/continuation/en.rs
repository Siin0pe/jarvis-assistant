//! English words that open a sentence taking the last request back.

/// The words that open a sentence that takes the last request back, beside
/// the ones that cut Jarvis.
pub(super) const TAKES_BACK: &[&str] = &[
    "no",
    "nope",
    "wait",
    "sorry",
    "actually",
    "rather",
    "cancel",
    "forget",
    "nevermind",
];

/// Sounds of someone who hesitates before them.
pub(super) const SOUNDS: &[&str] = &["ah", "oh", "but"];

/// Whether `words`, after the sounds, take the last request back in English.
pub(super) fn takes_back(words: &[&str]) -> bool {
    words
        .first()
        .is_some_and(|first| TAKES_BACK.contains(first))
}
