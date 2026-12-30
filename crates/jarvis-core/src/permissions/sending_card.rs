//! What a card shows of a mail a plugin sends (ADR-0162) and of every call of
//! a connection (ADR-0122): everything the call holds, taken from its
//! arguments and never from what the model said of them. What sends or cannot
//! be taken back is also said in the card's title and Jarvis's sentence, who
//! gets it on one line. The user reads a mail whole before it leaves.

use std::borrow::Cow;

use crate::messages;
use jarvis_protocol::connection::{gmail, outlook};
use jarvis_protocol::{CONNECTION_OWNER_PREFIX, Lang, PermissionReason, PlannedCall, ToolCall};
use serde_json::{Map, Value};

/// The arguments shown first: the recipients, then the subject.
const FIRST: [&str; 4] = ["to", "cc", "bcc", "subject"];

/// The arguments shown last: the text of a mail.
const TEXTS: [&str; 2] = ["body", "forwardText"];

/// Shows each such call of `calls` whole, and rewrites what Jarvis says of one
/// that sends or cannot be taken back in `said` (one sentence per call, in the
/// same order).
pub(super) fn word(calls: &mut [PlannedCall], said: &mut [String], lang: Lang) {
    for (planned, said) in calls.iter_mut().zip(said) {
        let owner = planned.call.plugin_id.as_str();
        let connected = owner.starts_with(CONNECTION_OWNER_PREFIX);
        let title = match planned.reason {
            Some(PermissionReason::SendMail) => Some(
                mail_of(&planned.call, lang)
                    .unwrap_or_else(|| messages::use_tool_online(lang, &planned.call.tool)),
            ),
            // Its `to` may be a date, a folder or an account.
            Some(PermissionReason::OnlineIrreversible) if connected => {
                Some(title(&planned.call, lang))
            }
            _ => None,
        };
        if !connected && title.is_none() {
            continue;
        }
        let nothing = Map::new();
        let arguments = planned.call.arguments.as_object().unwrap_or(&nothing);
        // An empty block would show on the card of a call with no argument.
        planned.value = (!arguments.is_empty()).then(|| whole(arguments, lang));
        let Some(title) = title else {
            continue;
        };
        planned.call.summary = Some(title.clone());
        said.clone_from(&title);
        planned.summary = title;
    }
}

/// What a call that cannot be taken back does, on one line.
fn title(call: &ToolCall, lang: Lang) -> String {
    let event = [outlook::CREATE_EVENT, outlook::UPDATE_EVENT].contains(&call.tool.as_str());
    match &call.label {
        // Jarvis's own tools (ADR-0189): their step is known, asked each time
        // since Microsoft mails the guests. Only the catalogue gives them a
        // label: another server's tool of the same name is not one.
        Some(label) if event => label.get(lang).to_owned(),
        _ => messages::use_tool_online(lang, &call.tool),
    }
}

/// The mail `call` sends and to whom, as its card's title and for its receipt
/// (ADR-0132); `None` without a recipient. Only for a call whose reason is
/// `PermissionReason::SendMail`: its name does not say it sends a mail.
pub(super) fn mail_of(call: &ToolCall, lang: Lang) -> Option<String> {
    let to = recipients_of(call)?;
    Some(if call.tool == gmail::FORWARD {
        messages::mail_forward(lang, &to)
    } else {
        messages::mail_send(lang, &to)
    })
}

/// Who gets the mail `call` sends, copies included; `None` without a
/// recipient.
pub(super) fn recipients_of(call: &ToolCall) -> Option<String> {
    let arguments = call.arguments.as_object()?;
    let to = ["to", "cc", "bcc"]
        .iter()
        .filter_map(|&name| arguments.get(name))
        .map(shown)
        .filter(|people| !people.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    (!to.is_empty()).then_some(to)
}

/// Every argument, each on its line; the text of a mail last, after an
/// empty line, as a mail reads.
pub(super) fn whole(arguments: &Map<String, Value>, lang: Lang) -> String {
    let mut lines: Vec<String> = Vec::with_capacity(arguments.len() + 2);
    let rest = arguments
        .keys()
        .map(String::as_str)
        .filter(|name| !FIRST.contains(name) && !TEXTS.contains(name));
    for name in FIRST.into_iter().chain(rest) {
        if let Some(value) = arguments.get(name) {
            let (label, value) = (label(name, lang), shown(value));
            lines.push(messages::field_line(lang, &label, &value));
        }
    }
    for text in TEXTS.iter().filter_map(|&name| arguments.get(name)) {
        lines.push(String::new());
        lines.push(shown(text));
    }
    lines.join("\n")
}

/// The name of an argument as the user reads it; a service's own otherwise.
fn label(name: &str, lang: Lang) -> Cow<'_, str> {
    let words = match name {
        "to" => messages::field_to,
        "cc" => messages::field_cc,
        "bcc" => messages::field_bcc,
        "subject" => messages::field_subject,
        "reply" => messages::field_reply,
        _ => return Cow::Borrowed(name),
    };
    Cow::Owned(words(lang))
}

/// A value without its JSON quotes; the items of a list after one another.
fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(shown).collect::<Vec<_>>().join(", "),
        Value::Object(fields) => fields
            .iter()
            .map(|(name, value)| format!("{name} {}", shown(value)))
            .collect::<Vec<_>>()
            .join(", "),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{AlwaysOffer, Decision, PluginId, ToolCallId, ToolLabel};
    use serde_json::json;

    use super::*;

    fn worded(tool: &str, reason: PermissionReason, arguments: Value) -> (PlannedCall, String) {
        let connection = format!("{CONNECTION_OWNER_PREFIX}mail-1");
        worded_for(&connection, tool, Some(reason), arguments)
    }

    fn worded_for(
        owner: &str,
        tool: &str,
        reason: Option<PermissionReason>,
        arguments: Value,
    ) -> (PlannedCall, String) {
        let mut calls = [PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new(owner),
                tool: tool.to_owned(),
                arguments,
                decision: Some(Decision::Ask),
                summary: None,
                label: None,
            },
            summary: tool.to_owned(),
            read_only: false,
            reason,
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }];
        let mut said = ["Utiliser un outil".to_owned()];
        word(&mut calls, &mut said, Lang::Fr);
        let ([call], [said]) = (calls, said);
        (call, said)
    }

    #[test]
    fn a_mail_is_shown_whole_with_its_hidden_recipients() {
        let (call, said) = worded(
            gmail::SEND_MESSAGE,
            PermissionReason::SendMail,
            json!({
                "body": "Bonjour Paul,\nje serai là.",
                "bcc": ["cache@example.com"],
                "subject": "Réunion",
                "to": ["paul@example.com"],
                "replyToMessageId": "m1",
            }),
        );
        assert_eq!(
            said,
            "Envoyer un mail à paul@example.com, cache@example.com"
        );
        assert_eq!(call.summary, said);
        assert_eq!(
            call.value.as_deref(),
            Some(
                "À : paul@example.com\nCopie cachée : cache@example.com\nObjet : Réunion\n\
                 replyToMessageId : m1\n\nBonjour Paul,\nje serai là."
            )
        );
    }

    #[test]
    fn an_outlook_sending_names_who_gets_the_mail_and_shows_it_whole() {
        let (call, said) = worded(
            jarvis_protocol::connection::outlook::SEND_MESSAGE,
            PermissionReason::SendMail,
            json!({ "to": ["paul@example.com"], "subject": "Devis", "body": "Bonjour." }),
        );
        assert_eq!(said, "Envoyer un mail à paul@example.com");
        assert_eq!(call.summary, said);
        assert_eq!(
            call.value.as_deref(),
            Some("À : paul@example.com\nObjet : Devis\n\nBonjour.")
        );
    }

    #[test]
    fn a_mail_a_plugin_sends_is_shown_whole() {
        let mut calls = [PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new("jarvis.mail"),
                tool: "mail.send".to_owned(),
                arguments: json!({
                    "to": "paul@example.com",
                    "cc": "lea@example.com",
                    "subject": "Devis",
                    "body": "Bonjour Paul.",
                    "reply": { "uid": 4 },
                }),
                decision: Some(Decision::Ask),
                summary: None,
                label: None,
            },
            summary: "Envoyer".to_owned(),
            read_only: false,
            reason: Some(PermissionReason::SendMail),
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }];
        let mut said = ["Envoyer".to_owned()];
        word(&mut calls, &mut said, Lang::Fr);
        assert_eq!(
            said,
            ["Envoyer un mail à paul@example.com, lea@example.com"]
        );
        assert_eq!(
            calls[0].value.as_deref(),
            Some(
                "À : paul@example.com\nCopie : lea@example.com\nObjet : Devis\n\
                 En réponse au mail : uid 4\n\nBonjour Paul."
            )
        );
    }

    #[test]
    fn a_field_takes_the_colon_of_its_language() {
        let arguments = Map::from_iter([("to".to_owned(), json!("paul@example.com"))]);
        assert_eq!(whole(&arguments, Lang::En), "To: paul@example.com");
        assert_eq!(whole(&arguments, Lang::Fr), "À : paul@example.com");
    }

    #[test]
    fn another_services_tool_shows_every_argument_it_has() {
        let (call, said) = worded(
            "send_chat",
            PermissionReason::OnlineIrreversible,
            json!({ "channel": "général", "text": "Salut", "urgent": true }),
        );
        assert_eq!(said, "Utiliser « send_chat » en ligne");
        assert_eq!(
            call.value.as_deref(),
            Some("channel : général\ntext : Salut\nurgent : true")
        );
    }

    #[test]
    fn a_tool_that_sends_no_mail_names_none_from_its_to() {
        for (tool, to) in [
            ("delete_events", "2027-01-01"),
            ("delete_forwarding_rule", "paul@example.com"),
            ("replace_range", "B4"),
            ("move_file", "archive"),
            ("send_money", "paul@example.com"),
            ("forward_port", "8080"),
        ] {
            let (call, said) = worded(
                tool,
                PermissionReason::OnlineIrreversible,
                json!({ "to": to }),
            );
            assert_eq!(said, format!("Utiliser « {tool} » en ligne"));
            assert_eq!(call.summary, said);
            assert_eq!(call.value, Some(format!("À : {to}")));
        }
    }

    #[test]
    fn a_mail_forwarded_says_so() {
        let (call, said) = worded(
            gmail::FORWARD,
            PermissionReason::SendMail,
            json!({ "to": ["paul@example.com"], "messageId": "m1" }),
        );
        assert_eq!(said, "Transférer un mail à paul@example.com");
        assert_eq!(call.summary, said);
    }

    #[test]
    fn a_tool_that_can_be_taken_back_is_shown_whole_and_keeps_its_words() {
        let (call, said) = worded(
            "create_draft",
            PermissionReason::OnlineService,
            json!({ "to": ["paul@example.com"], "body": "Bonjour." }),
        );
        assert_eq!(
            call.value.as_deref(),
            Some("À : paul@example.com\n\nBonjour.")
        );
        assert_eq!(call.summary, "create_draft");
        assert_eq!(call.call.summary, None);
        assert_eq!(said, "Utiliser un outil");
    }

    #[test]
    fn a_connection_call_is_shown_whatever_its_reason() {
        let connection = format!("{CONNECTION_OWNER_PREFIX}mail-1");
        let (call, _) = worded_for(
            &connection,
            "create_label",
            None,
            json!({ "name": "Devis" }),
        );
        assert_eq!(call.value.as_deref(), Some("name : Devis"));
    }

    #[test]
    fn a_call_without_arguments_has_no_block() {
        for reason in [
            PermissionReason::OnlineService,
            PermissionReason::OnlineIrreversible,
        ] {
            let (call, _) = worded("empty_trash", reason, json!({}));
            assert_eq!(call.value, None);
        }
    }

    #[test]
    fn a_plugin_that_sends_no_mail_is_left_as_it_is() {
        let (call, said) = worded_for(
            "jarvis.files",
            "files.delete",
            Some(PermissionReason::OnlineIrreversible),
            json!({ "path": "notes.txt" }),
        );
        assert_eq!((call.value, said.as_str()), (None, "Utiliser un outil"));
    }

    #[test]
    fn only_jarviss_outlook_event_is_titled_by_its_step() {
        let (mut call, said) = worded(
            outlook::CREATE_EVENT,
            PermissionReason::OnlineIrreversible,
            json!({}),
        );
        // Another server's tool, which has no label.
        assert_eq!(said, "Utiliser « outlook_create_event » en ligne");

        call.call.label = Some(ToolLabel::en_fr("Create an event", "Créer un événement"));
        assert_eq!(title(&call.call, Lang::Fr), "Créer un événement");
    }
}
