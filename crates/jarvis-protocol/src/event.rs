//! Events published by the core (spec §6.7).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{ModelProfileId, PluginId, ToolCallId, TurnId};
use crate::model::ModelHealth;
use crate::permission::{PermissionRequest, UserDecision};
use crate::plugin::PluginState;
use crate::tool::{ToolCall, ToolResult};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::voice::ListenState;

/// The `type` of every [`Event`], for checks such as the widgets' event lists.
pub const EVENT_TYPES: &[&str] = &[
    "turn.started",
    "turn.delta",
    "tool.call",
    "tool.result",
    "permission.request",
    "permission.decision",
    "turn.ended",
    "speech.state",
    "listen.state",
    "telemetry.tick",
    "plugin.state",
    "model.health",
    "profile.changed",
    "voice.output",
];

/// An event with what every component needs to join logs (ENF-10).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EventEnvelope {
    /// Increasing number, per core run: a gap means a lost event.
    pub seq: u64,
    /// Monotonic time since the core started, in milliseconds.
    pub ts_ms: u64,
    /// The turn it belongs to, if any.
    pub turn_id: Option<TurnId>,
    /// The event.
    pub event: Event,
}

/// Events published by the core to the HUD, the CLI and the plugins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Event {
    /// A turn started.
    #[serde(rename = "turn.started")]
    TurnStarted {
        /// What the user asked.
        input: UserInput,
    },
    /// New answer text.
    #[serde(rename = "turn.delta")]
    TurnDelta {
        /// Text to append.
        text: String,
    },
    /// The engine calls a tool, before the `PermissionGate`.
    #[serde(rename = "tool.call")]
    ToolCall {
        /// The call.
        call: ToolCall,
    },
    /// A tool returned, failed or was refused.
    #[serde(rename = "tool.result")]
    ToolResult {
        /// The result.
        result: ToolResult,
    },
    /// The turn is suspended until the user answers this card.
    #[serde(rename = "permission.request")]
    PermissionRequest {
        /// The card to show.
        request: PermissionRequest,
    },
    /// The user answered a confirmation card.
    #[serde(rename = "permission.decision")]
    PermissionDecision {
        /// The call it answers.
        call_id: ToolCallId,
        /// The answer.
        decision: UserDecision,
    },
    /// A turn ended.
    #[serde(rename = "turn.ended")]
    TurnEnded {
        /// How it ended.
        status: TurnStatus,
        /// Latency measures.
        latency: LatencyStats,
        /// What went wrong, when `status` is `failed`.
        error: Option<String>,
    },
    /// Jarvis started or stopped speaking (orb "parole" state), relayed
    /// from `tts.started` / `tts.ended`.
    #[serde(rename = "speech.state")]
    SpeechState {
        /// `true` while the assistant's voice is playing.
        speaking: bool,
    },
    /// The listening state changed, including the automatic pause (EF-28).
    #[serde(rename = "listen.state")]
    ListenState {
        /// The new state.
        state: ListenState,
    },
    /// Telemetry for the HUD (EF-13), every second while the HUD is visible.
    #[serde(rename = "telemetry.tick")]
    TelemetryTick {
        /// VRAM used, in MiB.
        vram_used_mib: Option<u32>,
        /// VRAM available, in MiB.
        vram_total_mib: Option<u32>,
        /// GPU load, 0 to 100.
        gpu_percent: Option<f32>,
        /// Generation speed of the last answer.
        tokens_per_second: Option<f32>,
        /// First word heard on the last turn, in milliseconds.
        last_first_word_ms: Option<u32>,
        /// Context used by the current session, in tokens.
        context_used_tokens: u32,
        /// Context size of the profile, in tokens.
        context_max_tokens: u32,
    },
    /// A plugin changed state.
    #[serde(rename = "plugin.state")]
    PluginState {
        /// The plugin.
        plugin_id: PluginId,
        /// Its new state.
        state: PluginState,
    },
    /// The model server changed state: cold start, crash, restart (ENF-05).
    #[serde(rename = "model.health")]
    ModelHealth {
        /// The new state.
        health: ModelHealth,
    },
    /// The model profile changed (EF-12).
    #[serde(rename = "profile.changed")]
    ProfileChanged {
        /// The new profile.
        profile: ModelProfileId,
    },
    /// The assistant's voice was cut or restored (EF-14), by `voice.output`
    /// or by a spoken request.
    #[serde(rename = "voice.output")]
    VoiceOutput {
        /// `false`: answers are text only.
        enabled: bool,
    },
}
