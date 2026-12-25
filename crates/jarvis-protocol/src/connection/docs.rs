//! The names of Google Docs' tools that both the catalogue of Google's
//! servers and the confirmation card read (ADR-0148).

/// Reads a document's text and title, which the card of a change names.
pub const READ_DOC: &str = "read_doc";
/// The server's compound write tool, never offered to the model directly.
pub const UPDATE_DOC: &str = "update_doc";
/// Adds text at the end of a document.
pub const APPEND_TO_DOC: &str = "append_to_doc";
/// Replaces every matching occurrence in a document.
pub const REPLACE_IN_DOC: &str = "replace_in_doc";

/// The tools that change a document, each shown on its own card.
pub const CHANGES: &[&str] = &[APPEND_TO_DOC, REPLACE_IN_DOC];
