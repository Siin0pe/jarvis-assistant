//! What the permission gate knows of a connection's tool: nothing the
//! server claims. Its MCP annotations (`readOnlyHint` and the like) come
//! from a server Jarvis does not control, so none is trusted: every tool
//! is a change that acts on an account online, asked by default
//! (« Demander ») until the user sets it otherwise in « Fonctions » or the
//! rules, and its result is text from outside (ADR-0030). One whose name
//! says it cannot be taken back is asked each time (ADR-0122), and so is one
//! of another server unless its name says it only reads, drafts or labels: a
//! catalogue server's name can only make a tool asked more, never less.

use jarvis_protocol::{KnownServer, MailUse, PermissionReason, ToolAccess, ToolPolicy, ToolSpec};

use super::words::{self, Words};
use crate::messages;

/// The words of a tool that cannot be taken back, exposes data to others,
/// writes a formula, which can call an address on the internet, or replaces
/// every matching passage, which can empty a document (ADR-0122, ADR-0145,
/// ADR-0146, ADR-0148).
const IRREVERSIBLE: [&str; 23] = [
    "send",
    "reply",
    "forward",
    "delete",
    "share",
    "trash",
    "clear",
    "formula",
    "replace",
    "remove",
    "destroy",
    "purge",
    "drop",
    "erase",
    "publish",
    "post",
    "invite",
    "cancel",
    "pay",
    "transfer",
    "merge",
    "move",
    // Whole, so that `list_filters` stays a lookup.
    "create_filter",
];

/// The first words of a name that says its tool reads, drafts or sorts, the
/// only ones of a server Jarvis does not know that « Toujours » may cover.
const REVERSIBLE_VERBS: [&str; 14] = [
    "get", "list", "search", "read", "find", "fetch", "view", "count", "check", "describe",
    "suggest", "draft", "label", "unlabel",
];

/// The words that say a tool writes, whatever its first word says
/// (`get_or_create_note`).
const WRITES: [&str; 8] = [
    "create", "add", "update", "set", "write", "insert", "upload", "edit",
];

/// Why `tool`, of the catalogue's `server` or of another one, asks. A
/// catalogue service may declare why a tool asks; otherwise the catalogue's
/// servers offer a closed list of tools, so a name is enough to tell which
/// of them cannot be taken back. Another server's name says nothing.
pub(super) fn reason(server: Option<&KnownServer>, tool: &str) -> PermissionReason {
    if let Some(reason) = server
        .and_then(|server| server.tool(tool))
        .and_then(|tool| tool.confirm)
    {
        return reason;
    }
    let name = tool.to_lowercase();
    let holds = |words: &[&str]| words.iter().any(|word| name.contains(word));
    let unknown = server.is_none()
        && (holds(&WRITES) || !REVERSIBLE_VERBS.contains(&first_word(tool).as_str()));
    if holds(&IRREVERSIBLE) || unknown {
        PermissionReason::OnlineIrreversible
    } else {
        PermissionReason::OnlineService
    }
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

/// The first word of a tool's name, lowercased: it ends at a separator, a
/// digit or a capital (`getEvent`).
fn first_word(tool: &str) -> String {
    let mut chars = tool.chars();
    chars
        .next()
        .into_iter()
        .chain(chars.take_while(char::is_ascii_lowercase))
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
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
        .map(|tool| tool.card.clone())
        .unwrap_or_default();
    ToolPolicy {
        ids: given_ids(server, spec),
        name: spec.name.clone(),
        confirm: Some(reason(server, &spec.name)),
        confirm_when: None,
        access: ToolAccess::Changes,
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
/// one asks by default (« Demander »), « Toujours » stays allowed, and its
/// result is text from outside. Its receipt does not say « online ».
pub(super) fn for_local_tool(spec: &ToolSpec) -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
        name: spec.name.clone(),
        confirm: Some(PermissionReason::OnlineService),
        confirm_when: None,
        access: ToolAccess::Changes,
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
    use jarvis_protocol::connection::outlook;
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
    fn a_connection_tool_is_a_change_that_asks_by_default() {
        let server = server("google_calendar");
        let policy = for_tool(server.as_ref(), &spec("events.create"));
        assert_eq!(policy.confirm, Some(PermissionReason::OnlineService));
        assert!(!policy.access.reads_only());
        assert!(policy.untrusted_output);
        assert!(!policy.hears_request);
    }

    #[test]
    fn a_local_connections_tool_asks_by_default_and_allows_always() {
        let policy = for_local_tool(&spec("delete_everything"));
        assert_eq!(policy.confirm, Some(PermissionReason::OnlineService));
        assert!(!policy.confirm.unwrap().this_time_only());
        assert!(!policy.access.reads_only());
        assert!(policy.untrusted_output);
        assert!(!policy.hears_request);
        let receipt = policy.receipt.expect("a receipt");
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
    fn a_lookup_jarvis_knows_is_judged_as_any_other_tool() {
        let tool = spec("search_threads");
        let gmail = server("gmail");
        let known = for_tool(gmail.as_ref(), &tool);
        let other = for_tool(None, &tool);
        assert_eq!(known.receipt, None);
        assert_eq!(
            ToolPolicy {
                receipt: other.receipt.clone(),
                ..known
            },
            other
        );
    }

    #[test]
    fn outlooks_sending_alone_is_asked_each_time_and_its_draft_is_a_draft() {
        let outlook = server("outlook");
        for &tool in outlook::OFFERED {
            assert_eq!(
                reason(outlook.as_ref(), tool).this_time_only(),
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
                reason(calendar.as_ref(), tool).this_time_only(),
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
    fn only_the_mail_servers_own_sending_tools_send_a_mail() {
        let asks = |id: Option<&str>, tool: &str| {
            let server = id.and_then(server);
            for_tool(server.as_ref(), &spec(tool)).confirm
        };
        let sending = |id: &str, offered: &[&'static str]| -> Vec<&'static str> {
            offered
                .iter()
                .copied()
                .filter(|tool| asks(Some(id), tool) == Some(PermissionReason::SendMail))
                .collect()
        };
        let mut names = sending("gmail", jarvis_protocol::connection::gmail::OFFERED);
        assert_eq!(
            names,
            [
                jarvis_protocol::connection::gmail::SEND_MESSAGE,
                jarvis_protocol::connection::gmail::FORWARD
            ]
        );
        let from_outlook = sending("outlook", outlook::OFFERED);
        assert_eq!(from_outlook, [outlook::SEND_MESSAGE]);
        names.extend(from_outlook);
        // The same names elsewhere may send anything, or nothing.
        for id in [None, Some("google_calendar")] {
            for tool in names.iter().chain(&["delete_forwarding_rule"]) {
                assert_eq!(
                    asks(id, tool),
                    Some(PermissionReason::OnlineIrreversible),
                    "{id:?} {tool}"
                );
            }
        }
    }

    #[test]
    fn a_tool_that_sends_shares_or_deletes_is_asked_each_time() {
        let gmail = server("gmail");
        for tool in [
            "send_message",
            "sendMail",
            "reply",
            "forward",
            "delete_event",
            "share_file",
            "trash_file",
            "trash_message",
            "trash_thread",
            "batch_clear_values",
            "update_formulas",
            "replace_in_doc",
            "replace_in_slides",
            "create_filter",
            "remove_file",
            "destroy_index",
            "purge_queue",
            "drop_table",
            "erase_disk",
            "publish_page",
            "post_message",
            "invite_user",
            "cancel_event",
            "pay_invoice",
            "transfer_funds",
            "merge_branches",
            "move_file",
        ] {
            assert!(reason(gmail.as_ref(), tool).this_time_only(), "{tool}");
        }
        for tool in [
            "create_draft",
            "get_message",
            "list_filters",
            "label_thread",
            "create_file",
            "copy_file",
            "update_file",
            "append_values",
            "update_values",
            "read_doc",
            "append_to_doc",
            "read_slide_page",
            "add_slide",
        ] {
            assert!(!reason(gmail.as_ref(), tool).this_time_only(), "{tool}");
        }
    }

    #[test]
    fn another_servers_tool_is_asked_each_time_unless_its_name_only_reads_or_sorts() {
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
        ] {
            assert!(reason(None, tool).this_time_only(), "{tool}");
        }
        for tool in [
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
        ] {
            assert!(!reason(None, tool).this_time_only(), "{tool}");
        }
    }
}
