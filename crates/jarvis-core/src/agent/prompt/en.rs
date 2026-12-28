//! What the system prompt tells the model of English.

pub(super) const LANGUAGE: &str = "English";

/// The word that opens a request going on with the turn before.
pub(super) const AND: &str = "and";

/// The words of thanks, which go on with nothing.
pub(super) const THANKS: &[&str] = &["thanks", "thank"];
