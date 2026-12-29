//! What the permission gate knows of a connection's tool: nothing the
//! server claims. Its MCP annotations (`readOnlyHint` and the like) come
//! from a server Jarvis does not control, so none is trusted: every tool
//! is a change that acts on an account online, asked by default
//! (« Demander ») until the user sets it otherwise in « Fonctions » or the
//! rules, and its result is text from outside (ADR-0030). One whose name
//! says it cannot be taken back is asked each time (ADR-0122), and so is one
//! of another server unless its name says it only reads, drafts or labels: a
//! catalogue server's name can only make a tool asked more, never less.

use jarvis_protocol::{CatalogueId, PermissionReason, ToolAccess, ToolPolicy, ToolSpec};

use super::words::{self, Words};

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

/// Why `tool`, of the catalogue's `server` or of another one, asks. The
/// catalogue's servers offer a closed list of tools, so a name is enough to
/// tell which of them cannot be taken back.
pub(super) fn reason(server: Option<CatalogueId>, tool: &str) -> PermissionReason {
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

/// The gate's metadata for `spec`, a tool of a connection's server: the
/// catalogue's `server`, or another one. Its words and why it asks depend on
/// it.
pub(super) fn for_tool(server: Option<CatalogueId>, spec: &ToolSpec) -> ToolPolicy {
    let Words { label, receipt } = words::of(server, &spec.name);
    ToolPolicy {
        ids: Vec::new(),
        name: spec.name.clone(),
        confirm: Some(reason(server, &spec.name)),
        confirm_when: None,
        access: ToolAccess::Changes,
        summary: None,
        label,
        paths: Vec::new(),
        always_allow_by: None,
        content_by: None,
        untrusted_output: true,
        live_data: false,
        opens: Vec::new(),
        slow: None,
        receipt,
        suggestion: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_tool_is_a_change_that_asks_by_default() {
        let spec = ToolSpec {
            name: "events.create".to_owned(),
            description: "Creates an event.".to_owned(),
            input_schema: serde_json::json!({ "type": "object" }),
        };
        let policy = for_tool(Some(CatalogueId::GoogleCalendar), &spec);
        assert_eq!(policy.confirm, Some(PermissionReason::OnlineService));
        assert!(!policy.access.reads_only());
        assert!(policy.untrusted_output);
    }

    #[test]
    fn a_lookup_jarvis_knows_is_judged_as_any_other_tool() {
        let spec = ToolSpec {
            name: "search_threads".to_owned(),
            description: "Searches.".to_owned(),
            input_schema: serde_json::json!({ "type": "object" }),
        };
        let known = for_tool(Some(CatalogueId::Gmail), &spec);
        let other = for_tool(None, &spec);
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
    fn a_tool_that_sends_shares_or_deletes_is_asked_each_time() {
        let server = Some(CatalogueId::Gmail);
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
            assert!(reason(server, tool).this_time_only(), "{tool}");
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
            assert!(!reason(server, tool).this_time_only(), "{tool}");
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
