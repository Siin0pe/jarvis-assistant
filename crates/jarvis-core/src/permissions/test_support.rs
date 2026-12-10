//! Tool calls the permission tests build: one call of one tool, with no
//! arguments unless a test gives them.

use jarvis_protocol::{PluginId, ToolCall, ToolCallId};
use serde_json::json;

/// A call of `tool` of `plugin`, with no arguments.
pub(crate) fn call(plugin: &str, tool: &str) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(plugin),
        tool: tool.to_owned(),
        arguments: json!({}),
        decision: None,
        summary: None,
        label: None,
    }
}
