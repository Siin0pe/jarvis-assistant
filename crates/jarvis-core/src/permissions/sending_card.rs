//! What a card shows of a sending tool (ADR-0162) and of every call of a
//! connection (ADR-0122): its declared fields in order, then every argument
//! no field names raw, taken from the arguments and never from what the model
//! said of them. A tool that sends is also titled with its label and the
//! people its card declares, on the card and in Jarvis's sentence.

use std::borrow::Cow;
use std::collections::HashSet;

use crate::messages;
use jarvis_protocol::connection::outlook;
use jarvis_protocol::{
    CONNECTION_OWNER_PREFIX, CardField, CardFieldKind, Lang, MailUse, PlannedCall, ToolAsk,
    ToolCall, ToolLabel, ToolRules,
};
use serde_json::{Map, Value};

/// Shows each such call of `calls` whole, and rewrites what Jarvis says of one
/// that sends or cannot be taken back in `said` (one sentence per call, in the
/// same order). `rules` gives the parsed policy of a call, when the gate has
/// one.
pub(super) fn word<'a>(
    calls: &mut [PlannedCall],
    said: &mut [String],
    lang: Lang,
    rules: impl Fn(&ToolCall) -> Option<Cow<'a, ToolRules>>,
) {
    for (planned, said) in calls.iter_mut().zip(said) {
        let policy = rules(&planned.call);
        let card = policy
            .as_ref()
            .map_or(&[][..], |rules| rules.card.as_slice());
        let owner = planned.call.plugin_id.as_str();
        let connected = owner.starts_with(CONNECTION_OWNER_PREFIX);
        let sends = policy
            .as_ref()
            .is_some_and(|rules| rules.mail == Some(MailUse::Sends));
        let title = if sends {
            Some(
                sending_title(
                    &planned.call,
                    card,
                    policy
                        .as_ref()
                        .and_then(|rules| rules.label.as_ref())
                        .or(planned.call.label.as_ref()),
                    lang,
                )
                .unwrap_or_else(|| messages::use_tool_online(lang, &planned.call.tool)),
            )
        } else if connected && planned.effect.ask == ToolAsk::EachTime {
            // Its `to` may be a date, a folder or an account.
            Some(title(&planned.call, lang))
        } else {
            None
        };
        if !connected && card.is_empty() && title.is_none() {
            continue;
        }
        let nothing = Map::new();
        let arguments = planned.call.arguments.as_object().unwrap_or(&nothing);
        // An empty block would show on the card of a call with no argument.
        planned.value = (!arguments.is_empty()).then(|| whole(arguments, card, lang));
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

/// The title of a sending `call` (ADR-0132): its label and the people its
/// card declares, for example « Envoyer un mail à Paul »; `None` without a
/// people field or a label.
pub(super) fn sending_title(
    call: &ToolCall,
    card: &[CardField],
    label: Option<&ToolLabel>,
    lang: Lang,
) -> Option<String> {
    let people = people_of(call, card)?;
    let label = label?;
    Some(messages::with_people(lang, label.get(lang), &people))
}

/// Who the action goes to: the values of the `people` fields, in order, joined
/// with a comma; `None` when no field names anyone.
pub(super) fn people_of(call: &ToolCall, card: &[CardField]) -> Option<String> {
    let people: Vec<String> = card
        .iter()
        .filter(|field| field.kind == CardFieldKind::People)
        .filter_map(|field| call.arguments.pointer(&field.at))
        .map(shown_people)
        .filter(|people| !people.is_empty())
        .collect();
    (!people.is_empty()).then(|| people.join(", "))
}

/// The declared fields in order, each argument they do not name raw, then
/// each `text` field after an empty line.
pub(super) fn whole(arguments: &Map<String, Value>, card: &[CardField], lang: Lang) -> String {
    let declared: HashSet<&str> = card
        .iter()
        .filter_map(|field| field.at.strip_prefix('/'))
        .collect();
    let mut lines: Vec<String> = Vec::with_capacity(arguments.len() + 2);
    for field in card {
        let Some(key) = field.at.strip_prefix('/') else {
            continue;
        };
        let Some(value) = arguments.get(key) else {
            continue;
        };
        match field.kind {
            CardFieldKind::Line => {
                let label = field.label.as_ref().map_or(key, |label| label.get(lang));
                lines.push(messages::field_line(lang, label, &shown(value)));
            }
            CardFieldKind::People => {
                let label = field.label.as_ref().map_or(key, |label| label.get(lang));
                lines.push(messages::field_line(lang, label, &shown_people(value)));
            }
            CardFieldKind::Text => {}
        }
    }
    for (name, value) in arguments {
        if declared.contains(name.as_str()) {
            continue;
        }
        lines.push(messages::field_line(lang, name, &shown(value)));
    }
    for field in card
        .iter()
        .filter(|field| field.kind == CardFieldKind::Text)
    {
        let Some(key) = field.at.strip_prefix('/') else {
            continue;
        };
        let Some(text) = arguments.get(key) else {
            continue;
        };
        lines.push(String::new());
        lines.push(shown(text));
    }
    lines.join("\n")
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

/// The values of a `people` field: each person with its address, the name
/// before it when one is given, never alone in its place.
fn shown_people(value: &Value) -> String {
    match value {
        Value::Array(items) => items
            .iter()
            .map(shown_person)
            .collect::<Vec<_>>()
            .join(", "),
        other => shown_person(other),
    }
}

fn shown_person(value: &Value) -> String {
    match value {
        Value::Object(fields) => {
            let Some(email) = fields.get("email").and_then(Value::as_str) else {
                return shown(value);
            };
            match fields
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|name| !name.is_empty())
            {
                Some(name) => format!("{name} <{email}>"),
                None => email.to_owned(),
            }
        }
        Value::String(text) => text.clone(),
        other => shown(other),
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::connection::gmail;
    use jarvis_protocol::{
        AlwaysOffer, CatalogueId, Decision, Localized, PluginId, PluginManifest, ToolCallId,
        ToolEffect, ToolLabel,
    };
    use serde_json::json;

    use super::*;

    /// The rules of a known service's tool, as `connections::policy` builds
    /// them: its label and its card declaration.
    const ONLINE: ToolEffect = ToolEffect {
        changes: true,
        reversible: true,
        leaves: true,
        ask: ToolAsk::Default,
    };

    const EACH_TIME: ToolEffect = ToolEffect {
        changes: true,
        reversible: false,
        leaves: true,
        ask: ToolAsk::EachTime,
    };

    fn known_rules(tool: &str) -> Option<ToolRules> {
        let service = match tool {
            gmail::SEND_MESSAGE | gmail::FORWARD | gmail::CREATE_DRAFT => "gmail",
            outlook::SEND_MESSAGE | outlook::CREATE_DRAFT => "outlook",
            _ => return None,
        };
        let known = jarvis_protocol::mock::known_services();
        let known = known.service(&CatalogueId::new(service))?;
        let declared = known.tool(tool)?;
        let mut rules = crate::permissions::assess::core_policy("ui.show")?;
        rules.label = declared.label.clone();
        rules.card = declared.card.clone();
        rules.effect = declared.effect;
        rules.mail = match tool {
            gmail::SEND_MESSAGE | gmail::FORWARD | outlook::SEND_MESSAGE => Some(MailUse::Sends),
            gmail::CREATE_DRAFT | outlook::CREATE_DRAFT => Some(MailUse::Drafts),
            _ => None,
        };
        Some(rules)
    }

    fn worded(tool: &str, effect: ToolEffect, arguments: Value) -> (PlannedCall, String) {
        let connection = format!("{CONNECTION_OWNER_PREFIX}mail-1");
        worded_for(&connection, tool, effect, arguments)
    }

    fn worded_for(
        owner: &str,
        tool: &str,
        effect: ToolEffect,
        arguments: Value,
    ) -> (PlannedCall, String) {
        let rules = known_rules(tool);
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
            reason: None,
            effect,
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }];
        let mut said = ["Utiliser un outil".to_owned()];
        word(&mut calls, &mut said, Lang::Fr, |_| {
            rules.clone().map(Cow::Owned)
        });
        let ([call], [said]) = (calls, said);
        (call, said)
    }

    #[test]
    fn a_mail_is_shown_whole_with_its_hidden_recipients() {
        let (call, said) = worded(
            gmail::SEND_MESSAGE,
            EACH_TIME,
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
            EACH_TIME,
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
        let manifest =
            PluginManifest::from_toml(include_str!("../../../../plugins/mail/jarvis-plugin.toml"))
                .unwrap();
        let mut engine = manifest.engine.unwrap();
        let policy = engine
            .tools
            .drain(..)
            .find(|tool| tool.name == "mail.send")
            .unwrap();
        let rules = ToolRules::try_from(policy).unwrap();
        let mut calls = [PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new("jarvis.mail"),
                tool: "mail.send".to_owned(),
                arguments: json!({
                    "to": [
                        { "name": "Paul", "email": "paul@example.com" },
                        { "email": "lea@example.com" }
                    ],
                    "cc": [{ "name": "Copie", "email": "copie@example.com" }],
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
            reason: None,
            effect: EACH_TIME,
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }];
        let mut said = ["Envoyer".to_owned()];
        word(&mut calls, &mut said, Lang::Fr, |_| {
            Some(Cow::Owned(rules.clone()))
        });
        assert_eq!(
            said,
            [
                "Envoyer un mail à Paul <paul@example.com>, lea@example.com, \
              Copie <copie@example.com>"
            ]
        );
        assert_eq!(
            calls[0].value.as_deref(),
            Some(
                "À : Paul <paul@example.com>, lea@example.com\n\
                 Copie : Copie <copie@example.com>\nObjet : Devis\n\
                 En réponse au mail : uid 4\n\nBonjour Paul."
            )
        );
    }

    #[test]
    fn a_test_sending_tool_with_other_field_names_has_a_full_card() {
        let manifest = PluginManifest::from_toml(
            r#"
[plugin]
id = "jarvis.post"
name = "Post"
description = "Posts a message."
version = "0.1.0"
api = "1"
[engine]
mcp = [{ name = "post", bin = "jarvis-post" }]
[[engine.tools]]
name = "post.deliver"
effect = { changes = true, reversible = false, leaves = true, ask = "each-time" }
mail = "sends"
label = { en = "Post it", fr = "Poster" }
receipt = { en = "Posted", fr = "Posté" }
[[engine.tools.card]]
at = "/recipients"
kind = "people"
label = { en = "To", fr = "À" }
[[engine.tools.card]]
at = "/copy"
kind = "people"
label = { en = "Cc", fr = "Copie" }
[[engine.tools.card]]
at = "/title"
label = { en = "Title", fr = "Titre" }
[[engine.tools.card]]
at = "/message"
kind = "text"
"#,
        )
        .unwrap();
        let mut engine = manifest.engine.unwrap();
        let rules = ToolRules::try_from(engine.tools.remove(0)).unwrap();
        let mut calls = [PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new("jarvis.post"),
                tool: "post.deliver".to_owned(),
                arguments: json!({
                    "recipients": ["paul@example.com"],
                    "copy": ["lea@example.com"],
                    "title": "Bonjour",
                    "message": "Salut",
                    "extra": 42,
                }),
                decision: Some(Decision::Ask),
                summary: None,
                label: None,
            },
            summary: "Poster".to_owned(),
            read_only: false,
            reason: None,
            effect: EACH_TIME,
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }];
        let mut said = ["Poster".to_owned()];
        word(&mut calls, &mut said, Lang::Fr, |_| {
            Some(Cow::Owned(rules.clone()))
        });
        assert_eq!(said, ["Poster à paul@example.com, lea@example.com"]);
        assert_eq!(
            calls[0].value.as_deref(),
            Some(
                "À : paul@example.com\nCopie : lea@example.com\nTitre : Bonjour\n\
                 extra : 42\n\nSalut"
            )
        );
    }

    #[test]
    fn a_plugin_tool_that_declares_card_fields_shows_them() {
        let manifest = PluginManifest::from_toml(
            r#"
[plugin]
id = "jarvis.post"
name = "Post"
description = "Posts a message."
version = "0.1.0"
api = "1"
[engine]
mcp = [{ name = "post", bin = "jarvis-post" }]
[[engine.tools]]
name = "post.draft"
label = { en = "Draft", fr = "Brouillon" }
[[engine.tools.card]]
at = "/title"
label = { en = "Title", fr = "Titre" }
"#,
        )
        .unwrap();
        let mut engine = manifest.engine.unwrap();
        let rules = ToolRules::try_from(engine.tools.remove(0)).unwrap();
        let mut calls = [PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new("jarvis.post"),
                tool: "post.draft".to_owned(),
                arguments: json!({ "title": "Bonjour", "raw": true }),
                decision: Some(Decision::Ask),
                summary: None,
                label: None,
            },
            summary: "Brouillon".to_owned(),
            read_only: false,
            reason: None,
            effect: ONLINE,
            needs_validation: false,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }];
        let mut said = ["Brouillon".to_owned()];
        word(&mut calls, &mut said, Lang::Fr, |_| {
            Some(Cow::Owned(rules.clone()))
        });
        assert_eq!(said, ["Brouillon"]);
        assert_eq!(
            calls[0].value.as_deref(),
            Some("Titre : Bonjour\nraw : true")
        );
    }

    #[test]
    fn a_field_takes_the_colon_of_its_language() {
        let arguments = Map::from_iter([("to".to_owned(), json!("paul@example.com"))]);
        let card = [CardField {
            at: "/to".to_owned(),
            kind: CardFieldKind::People,
            label: Some(Localized::en_fr("To", "À")),
        }];
        assert_eq!(whole(&arguments, &card, Lang::En), "To: paul@example.com");
        assert_eq!(whole(&arguments, &card, Lang::Fr), "À : paul@example.com");
    }

    #[test]
    fn another_services_tool_shows_every_argument_it_has() {
        let (call, said) = worded(
            "send_chat",
            EACH_TIME,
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
            let (call, said) = worded(tool, EACH_TIME, json!({ "to": to }));
            assert_eq!(said, format!("Utiliser « {tool} » en ligne"));
            assert_eq!(call.summary, said);
            assert_eq!(call.value, Some(format!("to : {to}")));
        }
    }

    #[test]
    fn a_mail_forwarded_says_so() {
        let (call, said) = worded(
            gmail::FORWARD,
            EACH_TIME,
            json!({ "to": ["paul@example.com"], "messageId": "m1" }),
        );
        assert_eq!(said, "Transférer un mail à paul@example.com");
        assert_eq!(call.summary, said);
    }

    #[test]
    fn a_tool_that_can_be_taken_back_is_shown_whole_and_keeps_its_words() {
        let (call, said) = worded(
            "create_draft",
            ONLINE,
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
            ONLINE,
            json!({ "name": "Devis" }),
        );
        assert_eq!(call.value.as_deref(), Some("name : Devis"));
    }

    #[test]
    fn a_call_without_arguments_has_no_block() {
        for reason in [ONLINE, EACH_TIME] {
            let (call, _) = worded("empty_trash", reason, json!({}));
            assert_eq!(call.value, None);
        }
    }

    #[test]
    fn a_plugin_that_sends_no_mail_is_left_as_it_is() {
        let (call, said) = worded_for(
            "jarvis.files",
            "files.delete",
            EACH_TIME,
            json!({ "path": "notes.txt" }),
        );
        assert_eq!((call.value, said.as_str()), (None, "Utiliser un outil"));
    }

    #[test]
    fn only_jarviss_outlook_event_is_titled_by_its_step() {
        let (mut call, said) = worded(outlook::CREATE_EVENT, EACH_TIME, json!({}));
        // Another server's tool, which has no label.
        assert_eq!(said, "Utiliser « outlook_create_event » en ligne");

        call.call.label = Some(ToolLabel::en_fr("Create an event", "Créer un événement"));
        assert_eq!(title(&call.call, Lang::Fr), "Créer un événement");
    }
}
