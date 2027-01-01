//! The tool list the model reads. The descriptions say what a note is, against
//! a reminder and a memory: the core's prompt says nothing of it (ADR-0237).

use rmcp::model::Tool;

use crate::names::NotesTool;
use crate::note::TEXT_MAX_CHARS;

/// The plugin's tools, with the schemas the model reads.
pub(crate) fn list() -> Vec<Tool> {
    let text = |what: &str| {
        serde_json::json!({
            "type": "string",
            "maxLength": TEXT_MAX_CHARS,
            "description": what,
        })
    };
    let id = serde_json::json!({
        "type": "string",
        "description": "The note's id, such as n3, as notes.list or notes.add gave it."
    });
    vec![
        Tool::new(
            NotesTool::Add.name(),
            "Keep a note: a piece of information the user wants to find again later. A note \
            has no time and never rings, and it is not a preference about how you answer.",
            rmcp::object!({
                "type": "object",
                "properties": { "text": text("The information to keep, in the user's words.") },
                "required": ["text"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            NotesTool::List.name(),
            "List the user's notes, the newest first, each with its id and the start of its \
            text, or search them.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "A text to search for: only the notes that contain it are listed, whatever the case and the accents." }
                },
                "additionalProperties": false
            }),
        ),
        Tool::new(
            NotesTool::Read.name(),
            "Read the whole text of one note, of which notes.list gives only the start.",
            rmcp::object!({
                "type": "object",
                "properties": { "id": id },
                "required": ["id"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            NotesTool::Update.name(),
            "Replace the text of one note. The new text takes the place of the whole old \
            one: what is left out is lost. notes.list gives only the start of a note.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "id": id,
                    "text": text("The note's whole new text.")
                },
                "required": ["id", "text"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            NotesTool::Remove.name(),
            "Remove one of the user's notes.",
            rmcp::object!({
                "type": "object",
                "properties": { "id": id },
                "required": ["id"],
                "additionalProperties": false
            }),
        ),
    ]
}

#[cfg(test)]
#[path = "../../../../crates/jarvis-protocol/tests/support/descriptions.rs"]
mod descriptions;

#[cfg(test)]
mod tests {
    use super::{NotesTool, list};

    #[test]
    fn the_list_serves_every_tool_once_in_the_enum_s_order() {
        let served: Vec<String> = list().into_iter().map(|tool| tool.name.into()).collect();
        let named: Vec<&str> = NotesTool::ALL.iter().map(NotesTool::name).collect();
        assert_eq!(served, named);
    }

    #[test]
    fn no_description_quotes_a_user_or_orders_another_tool() {
        for tool in list() {
            super::descriptions::assert_described(&serde_json::json!(tool));
        }
    }
}
