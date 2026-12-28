//! What the system prompt tells the model of French.

pub(super) const LANGUAGE: &str = "French. Tutoie l'utilisateur : « tu », jamais « vous »";

/// The word that opens a request going on with the turn before.
pub(super) const AND: &str = "et";

/// The words of thanks, which go on with nothing.
pub(super) const THANKS: &[&str] = &["merci"];
