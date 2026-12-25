//! The names of Google Docs' tools that both the catalogue of Google's
//! servers and the confirmation card read, and the arguments of the two
//! changes, which the card shows and the session sends (ADR-0148).

use serde::Deserialize;
use serde_json::Value;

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

/// The arguments of [`APPEND_TO_DOC`].
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppendArguments {
    pub document_id: String,
    pub text: String,
}

/// The arguments of [`REPLACE_IN_DOC`].
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplaceArguments {
    pub document_id: String,
    pub find: String,
    /// Empty removes every occurrence of `find`.
    pub replace: String,
}

impl AppendArguments {
    /// `arguments`, or why they cannot run: a blank text would show as
    /// nothing on the card.
    pub fn parse(arguments: &Value) -> Result<Self, String> {
        let read = Self::deserialize(arguments).map_err(|err| err.to_string())?;
        not_blank("documentId", &read.document_id)?;
        not_blank("text", &read.text)?;
        Ok(read)
    }
}

impl ReplaceArguments {
    /// `arguments`, or why they cannot run: a blank `find` or `replace` would
    /// show as nothing on the card. An empty `replace` is said as such there.
    pub fn parse(arguments: &Value) -> Result<Self, String> {
        let read = Self::deserialize(arguments).map_err(|err| err.to_string())?;
        not_blank("documentId", &read.document_id)?;
        not_blank("find", &read.find)?;
        if !read.replace.is_empty() {
            not_blank("replace", &read.replace)?;
        }
        Ok(read)
    }
}

fn not_blank(argument: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("`{argument}` cannot be empty or only spaces"));
    }
    Ok(())
}
