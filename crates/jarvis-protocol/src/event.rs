//! Events published by the core (spec §6.7).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{ModelProfileId, PluginId, ToolCallId, TurnId};
use crate::permission::{PermissionRequest, UserDecision};
use crate::plugin::PluginStatus;
use crate::tool::{ToolCall, ToolResult};
use crate::turn::{TurnLatency, TurnStatus, UserInput};
use crate::voice::ListenState;

/// An event with the data every component needs to join logs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EventEnvelope {
    /// Increasing number, per core run.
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
    /// The engine calls a tool.
    #[serde(rename = "tool.call")]
    ToolCall {
        /// The call.
        call: ToolCall,
    },
    /// A tool returned.
    #[serde(rename = "tool.result")]
    ToolResult {
        /// The result.
        result: ToolResult,
    },
    /// A call waits for the user's confirmation.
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
        latency: TurnLatency,
    },
    /// Periodic resource usage, for the HUD gauges.
    #[serde(rename = "telemetry.tick")]
    TelemetryTick {
        /// CPU usage, 0 to 100.
        cpu_percent: f32,
        /// RAM used by Jarvis and its processes, in MiB.
        ram_used_mib: u32,
        /// VRAM used, in MiB, when a GPU is in use.
        vram_used_mib: Option<u32>,
    },
    /// A plugin's process changed state.
    #[serde(rename = "plugin.state")]
    PluginState {
        /// The plugin.
        plugin_id: PluginId,
        /// Its new state.
        status: PluginStatus,
    },
    /// The model profile changed.
    #[serde(rename = "profile.changed")]
    ProfileChanged {
        /// The new profile.
        profile_id: ModelProfileId,
    },
    /// The listening state changed.
    #[serde(rename = "listen.state")]
    ListenState {
        /// The new state.
        state: ListenState,
    },
}
