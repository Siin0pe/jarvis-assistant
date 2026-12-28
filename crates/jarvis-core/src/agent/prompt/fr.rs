//! What the system prompt tells the model of French.

pub(super) const LANGUAGE: &str = "French. Tutoie l'utilisateur : « tu », jamais « vous »";

/// Whether `words` of a short request go on with the turn before: it opens
/// with « et » and asks no thanks.
pub(super) fn goes_on(words: &[String]) -> bool {
    words.first().is_some_and(|first| first == "et") && !words.iter().any(|word| word == "merci")
}
