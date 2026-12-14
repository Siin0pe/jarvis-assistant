//! What the permission gate knows of a connection's tool: nothing the
//! server claims. Its MCP annotations (`readOnlyHint` and the like) come
//! from a server Jarvis does not control, so none is trusted: every tool
//! is a change, announced and validated as its permission in
//! « Fonctions » and the rules say, and its result is text from outside
//! (ADR-0030).

use jarvis_protocol::{ToolPolicy, ToolSpec};

/// The gate's metadata for `spec`, a tool of a connection's server.
pub(super) fn for_tool(spec: &ToolSpec) -> ToolPolicy {
    ToolPolicy {
        name: spec.name.clone(),
        confirm: None,
        confirm_when: None,
        read_only: false,
        shallow: false,
        summary: None,
        label: None,
        paths: Vec::new(),
        always_allow_by: None,
        untrusted_output: true,
    }
}
