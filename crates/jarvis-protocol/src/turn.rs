//! Sessions and turns (spec §6.2, DCD §7).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{ModelProfileId, PluginId, SessionId, TurnId};
use crate::tool::{ToolCall, ToolResult};
use crate::voice::Lang;

/// Name of the `tracing` span the orchestrator opens around each turn, with
/// the turn's id in its `turn_id` field (ENF-10).
///
/// The span is opened at the `ERROR` level, so that a level filter such as
/// `RUST_LOG=warn` keeps it. The application's logger
/// (`jarvis_storage::logs`) enables a span of this name at that level
/// whatever its filter says, so every line of a turn that the filter lets
/// through carries its `turn_id`, also under a filter that names only
/// another crate (`jarvis_model=debug`).
pub const TURN_SPAN: &str = "turn";

/// What the user asked, and how (EF-02).
///
/// Built by the core: `turn.submit` carries only text
/// ([`Command::TurnSubmit`](crate::Command::TurnSubmit)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
// Unknown fields are refused (ADR-0007 §6); every variant has fields, so
// serde applies `deny_unknown_fields` to all of them.
#[serde(
    tag = "source",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum UserInput {
    /// Typed in the HUD or sent by the CLI.
    Text {
        /// The request.
        text: String,
    },
    /// Final transcript of an utterance (`voice.final`).
    Voice {
        /// The transcript.
        text: String,
        /// The language it was said in.
        lang: Lang,
    },
    /// A plugin's widget button or radial menu entry (`tool.run`).
    Action {
        /// The plugin.
        plugin_id: PluginId,
        /// The label of the button or entry.
        text: String,
    },
    /// A spoken notice (a reminder of `jarvis.reminders`, a new mail). The
    /// core writes the answer itself ("Rappel : appeler Paul."), without
    /// the model, then keeps listening for the follow-up window, so "c'est
    /// fait" or "dans dix minutes" needs no wake word.
    Notice {
        /// The plugin it comes from, `None` for Jarvis.
        plugin_id: Option<PluginId>,
        /// The text.
        text: String,
    },
}

impl UserInput {
    /// The text of the request, whatever its source.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Text { text }
            | Self::Voice { text, .. }
            | Self::Action { text, .. }
            | Self::Notice { text, .. } => text,
        }
    }
}

/// Where a turn stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TurnStatus {
    /// The engine is working.
    Running,
    /// Suspended until the user answers a validation card.
    WaitingPermission,
    /// Finished normally.
    Done,
    /// Stopped by the user (barge-in, "stop", `turn.interrupt`, a new
    /// request). The partial answer is kept.
    Interrupted,
    /// Stopped by an error.
    Failed,
}

/// Latency measures of a turn, in milliseconds from the end of the request:
/// end of speech (`voice.final`) or the command's arrival.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LatencyStats {
    /// First text delta from the model.
    pub first_token_ms: Option<u32>,
    /// First word heard by the user (ENF-01). `None` when the voice is off.
    pub first_word_ms: Option<u32>,
    /// End of the turn.
    pub total_ms: u32,
}

/// One request and its answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Turn {
    /// Identifier.
    pub id: TurnId,
    /// The session it belongs to.
    pub session_id: SessionId,
    /// What the user asked.
    pub input: UserInput,
    /// Language of the answer: the request's for a spoken one, else
    /// `CoreSettings::language`.
    pub lang: Lang,
    /// The answer text so far; kept when the turn is interrupted.
    pub output: String,
    /// Where it stands.
    pub status: TurnStatus,
    /// The tool calls made, in order.
    pub tool_calls: Vec<ToolCall>,
    /// Their results, in the order they came.
    pub tool_results: Vec<ToolResult>,
    /// Latency measures, once the turn ended.
    pub latency: Option<LatencyStats>,
    /// Start, in milliseconds since the Unix epoch.
    pub started_at_ms: u64,
    /// End, in milliseconds since the Unix epoch.
    pub ended_at_ms: Option<u64>,
}

/// A conversation. Paused, resumed and closed by the core (EF-26, EF-27).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Session {
    /// Identifier.
    pub id: SessionId,
    /// The turns, oldest first.
    pub turns: Vec<Turn>,
    /// Model profile in use.
    pub profile: ModelProfileId,
    /// Creation, in milliseconds since the Unix epoch.
    pub created_at_ms: u64,
    /// Last activity, in milliseconds since the Unix epoch.
    pub updated_at_ms: u64,
}

/// Where the next page of `history.list` starts (EF-15): the last session
/// of the previous page.
///
/// Sessions are listed by last activity, newest first, then by identifier:
/// the pair is unique, so two sessions active at the same millisecond on
/// each side of a page boundary are both listed, once each.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct HistoryCursor {
    /// Last activity of that session, in milliseconds since the Unix epoch.
    pub updated_at_ms: u64,
    /// That session.
    pub session_id: SessionId,
}

impl HistoryCursor {
    /// The cursor that continues after `session`.
    #[must_use]
    pub fn after(session: &SessionSummary) -> Self {
        Self {
            updated_at_ms: session.updated_at_ms,
            session_id: session.id.clone(),
        }
    }
}

/// A past conversation, as listed by `history.list` (EF-15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SessionSummary {
    /// Identifier, for `history.get`.
    pub id: SessionId,
    /// Beginning of the first request, at most 120 characters.
    pub preview: String,
    /// Number of turns.
    pub turn_count: u32,
    /// Creation, in milliseconds since the Unix epoch.
    pub created_at_ms: u64,
    /// Last activity, in milliseconds since the Unix epoch.
    pub updated_at_ms: u64,
}
