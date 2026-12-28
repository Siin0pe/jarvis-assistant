//! The words the call rule reads around « Jarvis », each language in its own
//! module (`fr.rs`, `en.rs`), case folded and without accents
//! (`crate::words::fold`).
//!
//! The rule reads the words of both languages together: a transcript's
//! language comes from the recognizer, which can be wrong on a short phrase.

mod en;
mod fr;

/// Whether `key` is an interjection or a greeting that may stand before the
/// name.
pub(super) fn is_interjection(key: &str) -> bool {
    fr::INTERJECTIONS.contains(&key) || en::INTERJECTIONS.contains(&key)
}

/// Whether `key` is a greeting said alone with the name.
pub(super) fn is_greeting(key: &str) -> bool {
    fr::GREETINGS.contains(&key) || en::GREETINGS.contains(&key)
}
