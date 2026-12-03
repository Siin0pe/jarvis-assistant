//! Sessions and turns (spec §7).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{SessionId, TurnId};
use crate::tool::ToolCall;

/// What the user asked, and how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "source",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum UserInput {
    /// Typed in the HUD or sent by the CLI.
    Text {
        /// The request.
        text: String,
    },
    /// Final transcript of an utterance.
    Voice {
        /// The transcript.
        text: String,
    },
}

impl UserInput {
    /// The text of the request, whatever its source.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Text { text } | Self::Voice { text } => text,
        }
    }
}

/// Where a turn stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TurnStatus {
    /// The engine is working.
    Running,
    /// Suspended until the user answers a confirmation card.
    AwaitingPermission,
    /// Finished normally.
    Done,
    /// Stopped by the user (barge-in, "stop", `turn.interrupt`).
    Interrupted,
    /// Stopped by an error.
    Failed,
}

/// Latency measures carried by `turn.ended`, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TurnLatency {
    /// From the input to the first text delta.
    pub first_token_ms: Option<u32>,
    /// From the input to the first spoken audio.
    pub first_audio_ms: Option<u32>,
    /// From the input to the end of the turn.
    pub total_ms: u32,
}

/// One request and its answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Turn {
    /// Identifier.
    pub id: TurnId,
    /// The session it belongs to.
    pub session_id: SessionId,
    /// What the user asked.
    pub input: UserInput,
    /// Where it stands.
    pub status: TurnStatus,
    /// The answer text so far.
    pub answer: String,
    /// The tool calls made, in order.
    pub tool_calls: Vec<ToolCall>,
    /// Start, in milliseconds since the Unix epoch.
    pub started_at_ms: u64,
    /// End, in milliseconds since the Unix epoch.
    pub ended_at_ms: Option<u64>,
}

/// A conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Session {
    /// Identifier.
    pub id: SessionId,
    /// Short title, set once the first turn is known.
    pub title: Option<String>,
    /// Creation, in milliseconds since the Unix epoch.
    pub created_at_ms: u64,
    /// Last activity, in milliseconds since the Unix epoch.
    pub updated_at_ms: u64,
}
