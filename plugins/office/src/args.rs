//! The tools' arguments from the model, parsed into types with
//! `deny_unknown_fields` before anything touches Word (ADR-0007).

use rmcp::model::ErrorData;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::edit::{Edit, EditPlan};
use crate::error::OfficeError;
use crate::format::Format;

/// What `docx.read` takes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DocumentArgs {
    /// The document's window name, or its full path.
    pub(crate) document: String,
}

/// What `office.list_open` takes: nothing.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EmptyArgs {}

/// What `docx.edit` takes: one of `replace`, `insert` or `format`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EditArgs {
    /// The document's window name, or its full path.
    pub(crate) document: String,
    /// The change to make.
    action: Action,
    /// The text to find, for `replace` and `format`.
    find: Option<String>,
    /// The text that replaces every occurrence, for `replace`.
    replace: Option<String>,
    /// The text to insert at the end, for `insert`.
    text: Option<String>,
    /// The formatting to apply, for `format`.
    format: Option<Format>,
}

/// The three changes `docx.edit` offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    /// Find and replace every occurrence.
    Replace,
    /// Add text at the end of the document.
    Insert,
    /// Format every occurrence of a text.
    Format,
}

impl EditArgs {
    /// The plan these arguments ask for.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`] when the action's own argument is missing,
    /// blank where it must not be, or not a usable format.
    pub(crate) fn plan(self) -> Result<EditPlan, OfficeError> {
        let edit = match self.action {
            Action::Replace => Edit::Replace {
                find: required(self.find, "find")?,
                replace: self.replace.ok_or_else(|| {
                    OfficeError::Invalid("replace is required for a replacement".to_owned())
                })?,
            },
            Action::Insert => Edit::Insert {
                text: required(self.text, "text")?,
            },
            Action::Format => {
                let format = self.format.ok_or_else(|| {
                    OfficeError::Invalid("format is required for a format change".to_owned())
                })?;
                format.check()?;
                Edit::Format {
                    find: required(self.find, "find")?,
                    format,
                }
            }
        };
        Ok(EditPlan { edits: vec![edit] })
    }
}

/// A required text that is not empty.
fn required(value: Option<String>, name: &str) -> Result<String, OfficeError> {
    value
        .filter(|text| !text.is_empty())
        .ok_or_else(|| OfficeError::Invalid(format!("{name} is required and cannot be empty")))
}

/// Reads a tool's arguments, refusing an unknown field or a wrong shape.
///
/// # Errors
///
/// [`ErrorData`] with `invalid_params` when the JSON does not have the
/// tool's shape or holds a field it does not declare.
pub(crate) fn parse<T: DeserializeOwned>(arguments: Map<String, Value>) -> Result<T, ErrorData> {
    serde_json::from_value(Value::Object(arguments))
        .map_err(|error| ErrorData::invalid_params(error.to_string(), None))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn args(value: Value) -> Map<String, Value> {
        serde_json::from_value(value).expect("an object")
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let result = parse::<DocumentArgs>(args(json!({ "document": "a.docx", "range": 1 })));
        assert!(result.is_err());
        let result = parse::<EmptyArgs>(args(json!({ "document": "a.docx" })));
        assert!(result.is_err());
    }

    #[test]
    fn a_read_needs_a_document() {
        assert!(parse::<DocumentArgs>(args(json!({}))).is_err());
    }

    #[test]
    fn an_unknown_action_is_refused() {
        let result = parse::<EditArgs>(args(json!({
            "document": "a.docx",
            "action": "delete",
            "find": "x"
        })));
        assert!(result.is_err());
    }

    #[test]
    fn a_replacement_needs_both_texts_but_may_replace_with_nothing() {
        let missing_find = parse::<EditArgs>(args(json!({
            "document": "a.docx",
            "action": "replace",
            "replace": "new"
        })))
        .expect("the shape is right")
        .plan();
        assert!(missing_find.is_err());

        let missing_replace = parse::<EditArgs>(args(json!({
            "document": "a.docx",
            "action": "replace",
            "find": "old"
        })))
        .expect("the shape is right")
        .plan();
        assert!(missing_replace.is_err());

        let deleted = parse::<EditArgs>(args(json!({
            "document": "a.docx",
            "action": "replace",
            "find": "old",
            "replace": ""
        })))
        .expect("the shape is right")
        .plan()
        .expect("an empty replacement deletes the text");
        assert_eq!(
            deleted.edits,
            [Edit::Replace {
                find: "old".to_owned(),
                replace: String::new(),
            }]
        );
    }

    #[test]
    fn an_insert_needs_text() {
        let result = parse::<EditArgs>(args(json!({
            "document": "a.docx",
            "action": "insert"
        })))
        .expect("the shape is right")
        .plan();
        assert!(result.is_err());
    }

    #[test]
    fn a_format_needs_a_text_and_something_to_change() {
        let no_format = parse::<EditArgs>(args(json!({
            "document": "a.docx",
            "action": "format",
            "find": "old"
        })))
        .expect("the shape is right")
        .plan();
        assert!(no_format.is_err());

        let empty_format = parse::<EditArgs>(args(json!({
            "document": "a.docx",
            "action": "format",
            "find": "old",
            "format": {}
        })))
        .expect("the shape is right")
        .plan();
        assert!(empty_format.is_err());

        let bold = parse::<EditArgs>(args(json!({
            "document": "a.docx",
            "action": "format",
            "find": "old",
            "format": { "bold": true }
        })))
        .expect("the shape is right")
        .plan()
        .expect("a known field is enough");
        assert_eq!(
            bold.edits,
            [Edit::Format {
                find: "old".to_owned(),
                format: Format {
                    bold: Some(true),
                    ..Format::default()
                },
            }]
        );
    }
}
