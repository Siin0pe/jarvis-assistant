//! The tool list the model reads.

use rmcp::model::Tool;
use serde_json::json;

use super::args::{LIST_DEFAULT, LIST_MAX};
use crate::names::MailTool;

/// The plugin's tools, with the schemas the model reads.
pub(crate) fn list() -> Vec<Tool> {
    let folder = || {
        json!({
            "type": "string",
            "description": "A folder's name, as mail.thread gives it; INBOX when left out."
        })
    };
    let uid = || {
        json!({
            "type": "integer",
            "minimum": 1,
            "description": "A mail's uid in its folder, as mail.list gives it."
        })
    };
    let person = || {
        json!({
            "type": "object",
            "properties": {
                "name": { "type": "string", "description": "The person's name, when known." },
                "email": { "type": "string", "description": "The person's mail address." }
            },
            "required": ["email"],
            "additionalProperties": false
        })
    };
    vec![
        Tool::new(
            MailTool::List.name(),
            format!(
                "List the latest mails of the user's mailbox, newest first, with each mail's uid, sender, subject and date. Lists {LIST_DEFAULT} mails unless the call asks for up to {LIST_MAX}. Reading marks no mail as read."
            ),
            rmcp::object!({
                "type": "object",
                "properties": {
                    "folder": folder(),
                    "limit": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": LIST_MAX,
                        "description": "How many mails to list."
                    },
                    "unread": {
                        "type": "boolean",
                        "description": "Only the unread mails."
                    }
                },
                "additionalProperties": false
            }),
        ),
        Tool::new(
            MailTool::Thread.name(),
            "Read a mail and the other mails of its conversation, sent ones included when the server marks a sent folder, oldest first, with their text and attachment names and sizes.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "folder": folder(),
                    "uid": uid()
                },
                "required": ["uid"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            MailTool::Send.name(),
            "Send a mail from the user's mailbox, with exactly these recipients, subject and text. The user reads the whole mail on a card and approves it before it leaves. An answer goes to the mail's Reply-To address when mail.thread gives one.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "to": { "type": "array", "minItems": 1, "items": person(), "description": "Recipients, one address each." },
                    "cc": { "type": "array", "minItems": 1, "items": person(), "description": "Copies, one address each." },
                    "subject": { "type": "string", "description": "The subject." },
                    "body": { "type": "string", "description": "The text." },
                    "reply": {
                        "type": "object",
                        "properties": { "folder": folder(), "uid": uid() },
                        "required": ["uid"],
                        "additionalProperties": false,
                        "description": "The mail this one answers, so it goes in its thread."
                    }
                },
                "required": ["to", "subject", "body"],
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
    use super::list;

    #[test]
    fn no_description_quotes_a_user_or_orders_another_tool() {
        for tool in list() {
            super::descriptions::assert_described(&serde_json::json!(tool));
        }
    }
}
