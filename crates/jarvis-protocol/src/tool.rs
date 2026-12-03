//! Tools exposed by plugins and calls made by the engine.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::ids::ToolCallId;

/// A tool as the model sees it (from the plugin's MCP `tools/list`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolSpec {
    /// Unique name, for example `files.read`.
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolCall {
    /// Identifier.
    pub id: ToolCallId,
    /// Name of the tool.
    pub tool: String,
    /// Arguments, as sent by the model.
    pub arguments: Value,
}

/// The result of a tool call, as sent back to the model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolResult {
    /// The call it answers.
    pub call_id: ToolCallId,
    /// Text content of the result, or the error message.
    pub content: String,
    /// `true` when the tool failed, was refused or timed out.
    pub is_error: bool,
}
