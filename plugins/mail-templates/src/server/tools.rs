//! The tool list the model reads. The descriptions say when to call each
//! tool and how a fill leads to the mail connection's send tool.

use rmcp::model::Tool;

use crate::names::TemplatesTool;
use crate::template::{FIELD_MAX_CHARS, NAME_MAX_CHARS};

/// The plugin's tools, with the schemas the model reads.
pub(crate) fn list() -> Vec<Tool> {
    let name = |what: &str| {
        serde_json::json!({
            "type": "string",
            "maxLength": NAME_MAX_CHARS,
            "description": what,
        })
    };
    vec![
        Tool::new(
            TemplatesTool::List.name(),
            "List the user's mail templates, each with its name, its fields in braces, its subject and its text. Call it when the user asks to write a mail from a template and its name is not clear.",
            rmcp::object!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        ),
        Tool::new(
            TemplatesTool::Add.name(),
            format!(
                "Only when the user asks to keep a template for later, never to write or send a mail: that is the send tool of their mail connection. Keep a mail template the user dictates: a name, a subject and a text, with the fields to fill written in braces, for example « Bonjour {{prénom}} ». A field's name holds {FIELD_MAX_CHARS} characters at most."
            ),
            rmcp::object!({
                "type": "object",
                "properties": {
                    "name": name("The template's name, in the user's words, « relance devis »."),
                    "subject": { "type": "string", "description": "The subject, on one line, with its fields in braces." },
                    "body": { "type": "string", "description": "The text, with its fields in braces." }
                },
                "required": ["name", "body"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            TemplatesTool::Update.name(),
            "Change one of the user's mail templates: its subject and its text, and its name when newName is given. The fields are written in braces, as for mail_templates.add.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "name": name("The template's name, as mail_templates.list gives it."),
                    "newName": name("Its new name, when the user renames it."),
                    "subject": { "type": "string", "description": "The new subject, on one line, with its fields in braces." },
                    "body": { "type": "string", "description": "The new text, with its fields in braces." }
                },
                "required": ["name", "body"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            TemplatesTool::Remove.name(),
            "Remove one of the user's mail templates.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "name": name("The template's name, as mail_templates.list gives it.")
                },
                "required": ["name"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            TemplatesTool::Fill.name(),
            "Fill one of the user's mail templates with the values of its fields; it sends nothing. Call it first whenever the user asks to send or write a mail from a template, with the values the request gives. When a field has no value yet, the result names it: ask the user, then call it again. With the filled subject and text, send the mail with the send tool of the user's mail (mail.send, or a Gmail or Outlook connection's).",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "name": name("The template's name, as the user says it or mail_templates.list gives it."),
                    "fields": {
                        "type": "object",
                        "additionalProperties": { "type": "string" },
                        "description": "Each field's name, without its braces, and its value."
                    }
                },
                "required": ["name"],
                "additionalProperties": false
            }),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::{TemplatesTool, list};

    #[test]
    fn the_list_serves_every_tool_once_in_the_enum_s_order() {
        let served: Vec<String> = list().into_iter().map(|tool| tool.name.into()).collect();
        let named: Vec<&str> = TemplatesTool::ALL.iter().map(TemplatesTool::name).collect();
        assert_eq!(served, named);
    }
}
