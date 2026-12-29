//! What the user said in the conversation, for the plugin that checks a day or
//! a time against it (ADR-0182). It passes in `_meta["jarvis/said"]` of a
//! `tools/call` ([`crate::MCP_META_SAID`]), never in the tool's arguments.

use serde::{Deserialize, Serialize};

use crate::ToolResult;

/// A message of the user, with what Jarvis said around it. A list of them goes
/// the newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaidTurn {
    /// The user's words, without the note on the files attached.
    pub said: String,
    /// The last text of Jarvis before them.
    pub before: String,
    /// The texts of Jarvis holding a question between these words and the
    /// user's message before, the newest first: what these words answer.
    pub questions: Vec<String>,
    /// Whether a reminder was made or changed for them.
    pub done: bool,
}

/// What came of a call sent with what the user said.
#[derive(Debug, Clone, PartialEq)]
pub struct SaidResult {
    /// The result of the call.
    pub result: ToolResult,
    /// Whether the server says it ran nothing of the call
    /// ([`crate::MCP_META_UNRUN`]).
    pub unrun: bool,
}

/// A result that says nothing of it is of a call that ran.
impl From<ToolResult> for SaidResult {
    fn from(result: ToolResult) -> Self {
        Self {
            result,
            unrun: false,
        }
    }
}
