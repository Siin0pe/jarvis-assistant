//! What the system prompt tells the model of English.

pub(super) const LANGUAGE: &str = "English";

/// Whether `words` of a short request go on with the turn before: it opens
/// with « and » and asks no thanks.
pub(super) fn goes_on(words: &[String]) -> bool {
    words.first().is_some_and(|first| first == "and")
        && !words
            .iter()
            .any(|word| matches!(word.as_str(), "thanks" | "thank"))
}
