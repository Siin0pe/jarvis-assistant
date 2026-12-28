//! What the permission gate knows of a connection's tool: nothing the
//! server claims. Its MCP annotations (`readOnlyHint` and the like) come
//! from a server Jarvis does not control, so none is trusted: every tool
//! is a change that acts on an account online, asked by default
//! (« Demander ») until the user sets it otherwise in « Fonctions » or the
//! rules, and its result is text from outside (ADR-0030). One whose name
//! says it sends or deletes is asked each time (ADR-0122): a name can only
//! make a tool asked more, never less.

use jarvis_protocol::{CatalogueId, PermissionReason, ToolAccess, ToolPolicy, ToolSpec};

use super::words::{self, Words};

/// The words of a tool that cannot be taken back, exposes data to others,
/// writes a formula, which can call an address on the internet, or replaces
/// every matching passage, which can empty a document (ADR-0122, ADR-0145,
/// ADR-0146, ADR-0148).
const IRREVERSIBLE: [&str; 9] = [
    "send", "reply", "forward", "delete", "share", "trash", "clear", "formula", "replace",
];

/// Why `tool`, a connection's, asks.
pub(super) fn reason(tool: &str) -> PermissionReason {
    let name = tool.to_lowercase();
    if IRREVERSIBLE.iter().any(|word| name.contains(word)) {
        PermissionReason::OnlineIrreversible
    } else {
        PermissionReason::OnlineService
    }
}

/// The gate's metadata for `spec`, a tool of a connection's server: the
/// catalogue's `server`, or another one. Only its words depend on it.
pub(super) fn for_tool(server: Option<CatalogueId>, spec: &ToolSpec) -> ToolPolicy {
    let Words { label, receipt } = words::of(server, &spec.name);
    ToolPolicy {
        ids: Vec::new(),
        name: spec.name.clone(),
        confirm: Some(reason(&spec.name)),
        confirm_when: None,
        access: ToolAccess::Changes,
        summary: None,
        label,
        paths: Vec::new(),
        always_allow_by: None,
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
        let policy = for_tool(None, &spec);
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
        ] {
            assert!(reason(tool).this_time_only(), "{tool}");
        }
        for tool in [
            "create_draft",
            "get_message",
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
            assert!(!reason(tool).this_time_only(), "{tool}");
        }
    }
}
