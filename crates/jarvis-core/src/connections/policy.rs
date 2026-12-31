//! What the permission gate knows of a connection's tool: nothing the
//! server claims. Its MCP annotations (`readOnlyHint` and the like) come
//! from a server Jarvis does not control, so none is trusted: every tool
//! is a change that acts on an account online, and its result is text from
//! outside (ADR-0030). A catalogue service declares its tools' effect; any
//! other tool, and every tool of a local program, asks each time (ADR-0122).

use jarvis_protocol::{KnownServer, MailUse, ToolAsk, ToolEffect, ToolPolicy, ToolSpec};

use super::words::{self, Words};
use crate::messages;

/// An online change that asks each time and cannot be allowed for good.
pub(super) const ONLINE_EACH_TIME: ToolEffect = ToolEffect {
    changes: true,
    reversible: false,
    leaves: true,
    ask: ToolAsk::EachTime,
};

/// What `tool`, of the catalogue's `server` or of another one, declares. A
/// catalogue service declares its tools' effect; a tool it does not declare
/// asks each time, whatever its name.
pub(super) fn effect(server: Option<&KnownServer>, tool: &str) -> ToolEffect {
    server
        .and_then(|server| server.tool(tool))
        .map_or(ONLINE_EACH_TIME, |tool| tool.effect)
}

/// What a connection's tool does for mails: its server declares nothing
/// Jarvis trusts, so only its name tells (`send_message`, `create_draft`).
fn mail_use(tool: &str) -> Option<MailUse> {
    let name = tool.to_lowercase();
    let holds = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if holds(&["send", "reply", "forward"]) {
        Some(MailUse::Sends)
    } else if holds(&["create_draft", "update_draft"]) {
        Some(MailUse::Drafts)
    } else {
        None
    }
}

/// The end of the name of an argument that holds an object's id.
const ID_SUFFIX: &str = "Id";

/// The arguments of `spec` that name an object by an id only `server` gives,
/// as JSON pointers: the model passes one it read, never one it made up
/// (ADR-0112). None for a file, whose id the user may give in a link, nor
/// for a server Jarvis does not know, whose names say nothing.
fn given_ids(server: Option<&KnownServer>, spec: &ToolSpec) -> Vec<String> {
    let Some(server) = server else {
        return Vec::new();
    };
    if !server.ids.required {
        return Vec::new();
    }
    let Some(properties) = spec.input_schema["properties"].as_object() else {
        return Vec::new();
    };
    properties
        .keys()
        .filter(|name| name.ends_with(ID_SUFFIX) && !server.ids.except.contains(name))
        .map(|name| format!("/{name}"))
        .collect()
}

/// The gate's metadata for `spec`, a tool of a connection's server: the
/// catalogue's `server`, or another one. Its words and why it asks depend on
/// it.
pub(super) fn for_tool(server: Option<&KnownServer>, spec: &ToolSpec) -> ToolPolicy {
    let Words { label, receipt } = words::of(server, &spec.name);
    let card = server
        .and_then(|server| server.tool(&spec.name))
        .map_or_default(|tool| tool.card.clone());
    ToolPolicy {
        ids: given_ids(server, spec),
        name: spec.name.clone(),
        effect: effect(server, &spec.name),
        confirm_when: None,
        shallow: false,
        summary: None,
        label,
        paths: Vec::new(),
        path_lookup: None,
        always_allow_by: None,
        content_by: None,
        untrusted_output: true,
        hears_request: false,
        mail: mail_use(&spec.name),
        opens: Vec::new(),
        slow: None,
        receipt,
        suggestion: None,
        card,
    }
}

/// The gate's metadata for a tool of a local connection (ADR-0181): every
/// one asks each time, and its result is text from outside. Its receipt does
/// not say « online ».
pub(super) fn for_local_tool(spec: &ToolSpec) -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
        name: spec.name.clone(),
        effect: ONLINE_EACH_TIME,
        confirm_when: None,
        shallow: false,
        summary: None,
        label: None,
        paths: Vec::new(),
        path_lookup: None,
        always_allow_by: None,
        content_by: None,
        untrusted_output: true,
        hears_request: false,
        mail: mail_use(&spec.name),
        opens: Vec::new(),
        slow: None,
        receipt: Some(messages::localized(messages::local_action_done)),
        suggestion: None,
        card: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::connection::{gmail, outlook};
    use jarvis_protocol::mock::known_services;

    use super::*;

    fn server(id: &str) -> Option<KnownServer> {
        known_services()
            .servers
            .into_iter()
            .find(|server| server.entry.id.as_str() == id)
    }

    fn spec(name: &str) -> ToolSpec {
        ToolSpec {
            name: name.to_owned(),
            description: String::new(),
            input_schema: serde_json::json!({ "type": "object" }),
        }
    }

    #[test]
    fn a_known_services_default_tool_asks_by_default() {
        let server = server("google_calendar");
        let policy = for_tool(server.as_ref(), &spec("create_event"));
        assert_eq!(
            policy.effect,
            ToolEffect {
                changes: true,
                reversible: true,
                leaves: true,
                ask: ToolAsk::Default,
            }
        );
        assert!(policy.effect.changes);
        assert!(policy.untrusted_output);
        assert!(!policy.hears_request);
    }

    #[test]
    fn a_local_connections_tool_asks_each_time_and_is_untrusted() {
        for name in ["delete_everything", "get_message", "get_and_wipe"] {
            let policy = for_local_tool(&spec(name));
            assert_eq!(policy.effect, ONLINE_EACH_TIME, "{name}");
            assert_eq!(policy.effect.ask, ToolAsk::EachTime, "{name}");
            assert!(policy.effect.changes, "{name}");
            assert!(policy.untrusted_output, "{name}");
            assert!(!policy.hears_request, "{name}");
        }
        let receipt = for_local_tool(&spec("delete_everything"))
            .receipt
            .expect("a receipt");
        assert!(!receipt.get(jarvis_protocol::Lang::Fr).contains("en ligne"));
        assert!(!receipt.get(jarvis_protocol::Lang::En).contains("online"));
    }

    #[test]
    fn a_connection_tool_says_by_its_name_alone_what_it_does_for_mails() {
        for (name, expected) in [
            ("send_message", Some(MailUse::Sends)),
            ("Reply_All", Some(MailUse::Sends)),
            ("forward", Some(MailUse::Sends)),
            ("create_draft", Some(MailUse::Drafts)),
            ("update_draft", Some(MailUse::Drafts)),
            ("search_threads", None),
            ("delete_draft", None),
        ] {
            let tool = spec(name);
            let gmail = server("gmail");
            let known = for_tool(gmail.as_ref(), &tool);
            assert_eq!(known.mail, expected, "{name}");
            assert_eq!(for_local_tool(&tool).mail, expected, "{name}");
        }
    }

    #[test]
    fn a_known_lookup_keeps_its_declared_effect_and_an_unknown_asks_each_time() {
        let tool = spec("search_threads");
        let gmail = server("gmail");
        let known = for_tool(gmail.as_ref(), &tool);
        let other = for_tool(None, &tool);
        assert_eq!(known.receipt, None);
        assert_eq!(known.effect.ask, ToolAsk::Default);
        assert_eq!(other.effect, ONLINE_EACH_TIME);
        assert!(other.receipt.is_some());
    }

    #[test]
    fn outlooks_sending_alone_is_asked_each_time_and_its_draft_is_a_draft() {
        let outlook = server("outlook");
        for &tool in outlook::OFFERED {
            assert_eq!(
                effect(outlook.as_ref(), tool).ask == ToolAsk::EachTime,
                tool == outlook::SEND_MESSAGE,
                "{tool}"
            );
        }
        assert_eq!(mail_use(outlook::SEND_MESSAGE), Some(MailUse::Sends));
        assert_eq!(mail_use(outlook::CREATE_DRAFT), Some(MailUse::Drafts));
        assert_eq!(mail_use(outlook::SEARCH_MESSAGES), None);

        let calendar = server("outlook_calendar");
        for &tool in outlook::CALENDAR_OFFERED {
            let writes = [outlook::CREATE_EVENT, outlook::UPDATE_EVENT].contains(&tool);
            assert_eq!(
                effect(calendar.as_ref(), tool).ask == ToolAsk::EachTime,
                writes,
                "{tool}"
            );
            assert_eq!(mail_use(tool), None, "{tool}");
        }
    }

    #[test]
    fn an_id_of_a_mail_or_an_event_must_come_from_a_tool() {
        let ids = |id: Option<&str>, names: &[&str]| {
            let properties: serde_json::Map<_, _> = names
                .iter()
                .map(|&name| (name.to_owned(), serde_json::json!({ "type": "string" })))
                .collect();
            let tool = ToolSpec {
                name: "get".to_owned(),
                description: String::new(),
                input_schema: serde_json::json!({ "type": "object", "properties": properties }),
            };
            let server = id.and_then(server);
            for_tool(server.as_ref(), &tool).ids
        };
        assert_eq!(
            ids(Some("gmail"), &["threadId", "body", "labelIds"]),
            ["/threadId"]
        );
        assert_eq!(
            ids(
                Some("google_calendar"),
                &["calendarId", "colorId", "eventId"]
            ),
            ["/eventId"]
        );
        assert_eq!(ids(Some("outlook"), &["messageId"]), ["/messageId"]);
        assert_eq!(ids(Some("outlook_calendar"), &["eventId"]), ["/eventId"]);
        // The user may paste a file's link, and another server's names say
        // nothing sure.
        assert_eq!(ids(Some("google_drive"), &["fileId"]), [""; 0]);
        assert_eq!(ids(None, &["threadId"]), [""; 0]);
    }

    #[test]
    fn every_known_services_tool_takes_the_effect_it_declares() {
        let known = known_services();
        for known_server in &known.servers {
            for tool in &known_server.tools {
                assert_eq!(
                    for_tool(Some(known_server), &spec(&tool.name)).effect,
                    tool.effect,
                    "{}: {}",
                    known_server.entry.id.as_str(),
                    tool.name
                );
            }
        }
        for (id, tool) in [
            ("gmail", gmail::SEND_MESSAGE),
            ("gmail", gmail::FORWARD),
            ("outlook", outlook::SEND_MESSAGE),
            ("outlook_calendar", outlook::CREATE_EVENT),
            ("outlook_calendar", outlook::UPDATE_EVENT),
        ] {
            let known = server(id);
            assert_eq!(
                for_tool(known.as_ref(), &spec(tool)).effect.ask,
                ToolAsk::EachTime,
                "{id}: {tool}"
            );
        }
    }

    #[test]
    fn an_unknown_servers_tool_asks_each_time_whatever_its_name() {
        for tool in [
            "remove_file",
            "post_message",
            "cancel_event",
            "create_note",
            "append_values",
            "events.create",
            "get_or_create_note",
            "getAndDeleteNote",
            "notion-search",
            "channels_list",
            "listing_publish",
            "getaway",
            "run",
            "",
            "get_message",
            "getEvent",
            "list_events",
            "search",
            "read_doc",
            "find-pages",
            "fetch.page",
            "view_board",
            "count_rows",
            "check_status",
            "describe_table",
            "suggest_time",
            "draft_note",
            "label_thread",
            "unlabel_thread",
            "get_and_wipe",
        ] {
            assert_eq!(effect(None, tool), ONLINE_EACH_TIME, "{tool}");
        }
    }

    #[test]
    fn an_undeclared_tool_of_a_known_server_asks_each_time_whatever_its_name() {
        let gmail = server("gmail");
        for tool in [
            "get_and_wipe",
            "sendMail",
            "delete_event",
            "share_file",
            "append_values",
            "read_doc",
        ] {
            assert_eq!(effect(gmail.as_ref(), tool), ONLINE_EACH_TIME, "{tool}");
        }
    }
}
