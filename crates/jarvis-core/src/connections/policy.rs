//! What the permission gate knows of a connection's tool: nothing the
//! server claims. Its MCP annotations (`readOnlyHint` and the like) come
//! from a server Jarvis does not control, so none is trusted: every tool
//! is a change that acts on an account online, asked by default
//! (« Demander ») until the user sets it otherwise in « Fonctions » or the
//! rules, and its result is text from outside (ADR-0030).

use jarvis_protocol::{PermissionReason, ToolPolicy, ToolSpec};

/// Why a connection's tool asks: the default permission of each of them.
pub(super) const REASON: PermissionReason = PermissionReason::OnlineService;

/// The gate's metadata for `spec`, a tool of a connection's server.
pub(super) fn for_tool(spec: &ToolSpec) -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
        name: spec.name.clone(),
        confirm: Some(REASON),
        confirm_when: None,
        read_only: false,
        changes_nothing: false,
        shallow: false,
        summary: None,
        label: None,
        paths: Vec::new(),
        always_allow_by: None,
        untrusted_output: true,
        slow: None,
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
        let policy = for_tool(&spec);
        assert_eq!(policy.confirm, Some(PermissionReason::OnlineService));
        assert!(!policy.read_only);
        assert!(policy.untrusted_output);
    }
}
