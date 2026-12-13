//! The tool list the model reads.

use rmcp::model::Tool;
use serde_json::json;

use super::args::{LIST_DEFAULT, LIST_MAX, MOVES_MAX};
use crate::names::MailTool;

/// The plugin's tools, with the schemas the model reads.
#[expect(
    clippy::too_many_lines,
    reason = "one tool list reads better in one piece"
)]
pub(crate) fn list() -> Vec<Tool> {
    let folder = || {
        json!({
            "type": "string",
            "description": "A folder's name, as mail.folders gives it; INBOX when left out."
        })
    };
    let uid = || {
        json!({
            "type": "integer",
            "minimum": 1,
            "description": "A mail's uid in its folder, as mail.list gives it."
        })
    };
    let reply = || {
        json!({
            "type": "object",
            "properties": { "folder": folder(), "uid": uid() },
            "required": ["uid"],
            "additionalProperties": false,
            "description": "The mail this one answers, so it goes in its thread."
        })
    };
    let empty = || {
        rmcp::object!({
            "type": "object",
            "properties": {},
            "additionalProperties": false
        })
    };
    vec![
        Tool::new(
            MailTool::Folders.name(),
            "List the mailbox's folders. Call it before sorting, to know the folders a mail can go to.",
            empty(),
        ),
        Tool::new(
            MailTool::List.name(),
            format!(
                "List the latest mails of a folder, newest first, with each mail's uid, sender, subject and date. Lists {LIST_DEFAULT} mails unless the call asks for up to {LIST_MAX}. Reading marks no mail as read."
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
            "Read a mail and the other mails of its conversation, sent ones included, oldest first, with their text. Call it when the user asks what a mail or a conversation says or asks for its summary, then answer from it.",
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
            MailTool::Rules.name(),
            "List the user's sorting rules, each a sentence with its id. Call it before sorting mails.",
            empty(),
        ),
        Tool::new(
            MailTool::RuleAdd.name(),
            "Add a sorting rule the user states, as one sentence that names the mails and the folder, for example « les factures d'EDF vont dans Factures ».",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "The rule, in the user's words." }
                },
                "required": ["text"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            MailTool::RuleRemove.name(),
            "Remove a sorting rule.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "The rule's id, as mail.rules gives it." }
                },
                "required": ["id"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            MailTool::Sort.name(),
            format!(
                "Move mails into folders, following the user's sorting rules (mail.rules) or request: each move names a mail (its folder and uid, from mail.list) and an existing folder (from mail.folders). At most {MOVES_MAX} moves per call. A trash or spam folder is refused as a destination. The result gives the sort's id, which mail.undo takes."
            ),
            rmcp::object!({
                "type": "object",
                "properties": {
                    "moves": {
                        "type": "array",
                        "minItems": 1,
                        "maxItems": MOVES_MAX,
                        "items": {
                            "type": "object",
                            "properties": {
                                "folder": folder(),
                                "uid": uid(),
                                "to": { "type": "string", "description": "The destination folder, as mail.folders gives it." }
                            },
                            "required": ["uid", "to"],
                            "additionalProperties": false
                        }
                    }
                },
                "required": ["moves"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            MailTool::Undo.name(),
            "Move the mails of a sort back into the folders they came from: the latest sort, or the one named.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "sort": { "type": "string", "description": "The sort's id, as mail.sort gave it; the latest when left out." }
                },
                "additionalProperties": false
            }),
        ),
        Tool::new(
            MailTool::Templates.name(),
            "List the user's writing templates, each with its id, its fields in braces, its subject and its text. Call it when the user asks to write from a template.",
            empty(),
        ),
        Tool::new(
            MailTool::TemplateAdd.name(),
            "Keep a writing template the user dictates: a name, a subject and a text, with the fields to fill written in braces, for example « Bonjour {prénom} ».",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "The template's name, in the user's words." },
                    "subject": { "type": "string", "description": "The subject, with its fields in braces." },
                    "body": { "type": "string", "description": "The text, with its fields in braces." }
                },
                "required": ["name", "body"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            MailTool::TemplateRemove.name(),
            "Remove a writing template.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "The template's id, as mail.templates gives it." }
                },
                "required": ["id"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            MailTool::Draft.name(),
            "Write a draft without sending it: from a template and its fields, or from a text, and for an answer from the mail it answers (its recipient and subject). Call it first whenever the user asks to write or answer a mail, then show the draft to the user.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "to": { "type": "string", "description": "Recipients, comma separated; for an answer, its sender when left out." },
                    "cc": { "type": "string", "description": "Copies, comma separated." },
                    "subject": { "type": "string", "description": "The subject; for an answer, Re: and its subject when left out." },
                    "body": { "type": "string", "description": "The text, when no template is used." },
                    "reply": reply(),
                    "template": { "type": "string", "description": "A template's id, as mail.templates gives it." },
                    "fields": {
                        "type": "object",
                        "additionalProperties": { "type": "string" },
                        "description": "The template's fields and their values."
                    }
                },
                "additionalProperties": false
            }),
        ),
        Tool::new(
            MailTool::Send.name(),
            "Send a mail the user has read and approved as a draft, with exactly its recipients, subject and text. Each mail is asked on a card before it leaves.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "to": { "type": "string", "description": "Recipients, comma separated, Name <address> or address." },
                    "cc": { "type": "string", "description": "Copies, comma separated." },
                    "subject": { "type": "string", "description": "The subject." },
                    "body": { "type": "string", "description": "The text." },
                    "reply": reply()
                },
                "required": ["to", "subject", "body"],
                "additionalProperties": false
            }),
        ),
    ]
}
