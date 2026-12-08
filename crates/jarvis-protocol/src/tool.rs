//! Tools exposed by plugins and calls made by the engine.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::ids::{PluginId, ToolCallId};
use crate::verdict::Decision;

/// A tool as the model sees it (from the plugin's MCP `tools/list`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ToolSpec {
    /// Unique name, for example `docx.edit`.
    pub name: String,
    /// What the tool does, for the model.
    pub description: String,
    /// JSON Schema of the arguments.
    pub input_schema: Value,
}

/// A tool call requested by the model.
///
/// `arguments` stays untyped here; a tool parses them into its own struct
/// before anything runs (ADR-0007).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ToolCall {
    /// Identifier.
    pub id: ToolCallId,
    /// The plugin that provides the tool.
    pub plugin_id: PluginId,
    /// Name of the tool.
    pub tool: String,
    /// Arguments, as sent by the model.
    pub arguments: Value,
    /// The `PermissionGate` decision, once taken.
    pub decision: Option<Decision>,
    /// The tool's `summary` filled with the arguments ("Chercher « météo
    /// Lyon »"), so the HUD never shows raw JSON; `None` without a template.
    pub summary: Option<String>,
}

/// The result of a tool call, as sent back to the model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ToolResult {
    /// The call it answers.
    pub call_id: ToolCallId,
    /// Content of the result, or a description of the error (MCP content).
    pub content: Vec<ToolContent>,
    /// How the call ended. The core alone says `refused`: a plugin's
    /// result is `done` or `failed`.
    pub outcome: ToolOutcome,
    /// How to undo what the tool did, when it can be undone (writes backed
    /// up, ADR-0007): the HUD shows an "Annuler" button that sends
    /// `tool.run`, and "annule" said aloud makes the model call it.
    pub undo: Option<Undo>,
}

/// How a tool call ended (JAR-172).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolOutcome {
    /// The tool did it.
    Done,
    /// The tool ran and failed, ran over 30 s, or could not be run.
    Failed,
    /// The call never ran: the permission gate refused it, for the user's
    /// answer, a rule, a guarded folder, or a call it could not check.
    Refused,
}

/// A call that undoes another, to a tool of the same plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Undo {
    /// The tool, declared by the same plugin.
    pub tool: String,
    /// Its arguments.
    pub arguments: Value,
    /// Button label, for example "Restaurer le texte d'origine".
    pub label: String,
}

/// One piece of a tool result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum ToolContent {
    /// Text.
    Text {
        /// The text.
        text: String,
    },
    /// An image for the model's vision (screen capture, `office.render`, EF-09).
    Image {
        /// MIME type, for example `image/png`.
        mime_type: String,
        /// Base64 data.
        data: String,
    },
}

/// Key of the MCP `_meta` field carrying the turn id on every `tools/call`,
/// so a plugin's logs join the core's (ENF-10).
pub const MCP_META_TURN_ID: &str = "jarvis/turnId";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_content_is_tagged_by_its_kind() {
        assert_eq!(
            serde_json::to_value(ToolContent::Text { text: "ok".into() }).unwrap(),
            serde_json::json!({ "type": "text", "text": "ok" })
        );
        assert_eq!(
            serde_json::to_value(ToolContent::Image {
                mime_type: "image/png".into(),
                data: "AAA".into(),
            })
            .unwrap(),
            serde_json::json!({
                "type": "image",
                "mimeType": "image/png",
                "data": "AAA",
            })
        );
    }

    #[test]
    fn the_mcp_turn_id_meta_is_jarvis_turn_id() {
        assert_eq!(MCP_META_TURN_ID, "jarvis/turnId");
    }
}
