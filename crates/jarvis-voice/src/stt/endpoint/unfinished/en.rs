//! English words that end no request, or hardly ever.

use super::word::is_one_of;

/// English words that end no request, or hardly ever: « turn it on »,
/// « what is it for », « where is it from » and « what is it made of » are
/// finished.
pub(super) const ENGLISH: &[&str] = &[
    // Hesitations.
    "uh", "um", "er", "hm", "hmm", // Conjunctions.
    "and", "or", "but", "because", "if", // Articles and determiners.
    "the", "a", "an", "my", "your", "our", "their", // Prepositions.
    "to",
];

/// Whether `last` ends an unfinished English sentence.
pub(super) fn is_unfinished(last: &str) -> bool {
    is_one_of(ENGLISH, last)
}
