//! The Google Docs tool names the protocol mock keeps for the core's tests
//! (JAR-728): the plugin owns the real ones.

/// Reads a document's text and title, which the card of a change names.
pub(crate) const READ_DOC: &str = "read_doc";
/// Adds text at the end of a document.
pub(crate) const APPEND_TO_DOC: &str = "append_to_doc";
/// Replaces every matching occurrence in a document.
pub(crate) const REPLACE_IN_DOC: &str = "replace_in_doc";
