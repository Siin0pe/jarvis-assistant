//! Events published by the core (spec §6.7).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{ModelProfileId, PlanId, PluginId, ToolCallId, TurnId};
use crate::model::ModelHealth;
use crate::permission::{PermissionRequest, ToolPlan, UserDecision};
use crate::plugin::PluginState;
use crate::reminder::Reminder;
use crate::settings::{CoreSettings, HudView, Notice, UpdateState};
use crate::tool::{ToolCall, ToolResult};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::voice::{ListenState, VoiceHealth};

/// The `type` of every [`Event`], for checks such as the widgets' event lists.
pub const EVENT_TYPES: &[&str] = &[
    "turn.started",
    "turn.delta",
    "tool.plan",
    "tool.call",
    "tool.progress",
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
    "theme.changed",
    "notice",
    "reminder.due",
    "reminder.changed",
    "settings.changed",
    "update.state",
    "voice.health",
    "voice.level",
    "ui.show",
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
    /// A turn started. When another turn was running, its `turn.ended
    /// { interrupted }` comes first.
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
    /// "Je vais …": what Jarvis is about to do, before any call of the step
    /// runs, shown and spoken. A `permission.request` follows when something
    /// needs validation. The HUD shows the calls as a list of steps that
    /// `tool.call`, `tool.progress` and `tool.result` tick off.
    #[serde(rename = "tool.plan")]
    ToolPlan {
        /// The plan.
        plan: ToolPlan,
    },
    /// A tool call starts, once the `PermissionGate` allowed it.
    #[serde(rename = "tool.call")]
    ToolCall {
        /// The call.
        call: ToolCall,
    },
    /// A long tool reports progress (MCP progress notifications), so the
    /// user sees it working and can decide to interrupt.
    #[serde(rename = "tool.progress")]
    ToolProgress {
        /// The running call.
        call_id: ToolCallId,
        /// What it is doing, for example "Lecture de la page 12 sur 40".
        message: Option<String>,
        /// Work done, in the tool's unit.
        progress: Option<f64>,
        /// Total work, when known.
        total: Option<f64>,
    },
    /// A tool returned, failed or was refused.
    #[serde(rename = "tool.result")]
    ToolResult {
        /// The result.
        result: ToolResult,
    },
    /// The plan just announced needs validation: "Je continue ?" is shown
    /// and spoken, and the turn waits for the answer.
    #[serde(rename = "permission.request")]
    PermissionRequest {
        /// The card to show.
        request: PermissionRequest,
    },
    /// The user answered a card, from the HUD, the CLI or by voice.
    #[serde(rename = "permission.decision")]
    PermissionDecision {
        /// The plan it answers.
        plan_id: PlanId,
        /// The answer.
        decision: UserDecision,
        /// Calls refused one by one.
        rejected: Vec<ToolCallId>,
    },
    /// A turn ended. Its cards still open are closed: the HUD removes them,
    /// and a late `permission.decide` is accepted and ignored.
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
    /// Telemetry for the HUD (EF-13), every second while the HUD is visible
    /// (`hud.visibility`).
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
    /// The theme changed (`theme.select`).
    #[serde(rename = "theme.changed")]
    ThemeChanged {
        /// The plugin whose theme is used, `None` for the Jarvis theme.
        plugin_id: Option<PluginId>,
    },
    /// Something to tell the user without being asked.
    #[serde(rename = "notice")]
    Notice {
        /// The notice.
        notice: Notice,
    },
    /// A reminder is due: the HUD shows it with "C'est fait" and "Plus
    /// tard" until answered; it is said aloud as a turn
    /// (`UserInput::Reminder`) when `spoken`, outside quiet hours, voice on,
    /// once no turn runs. At start, missed reminders come with `missed` and
    /// are said together.
    #[serde(rename = "reminder.due")]
    ReminderDue {
        /// The reminder, `ringing`.
        reminder: Reminder,
        /// Due while Jarvis was not running.
        missed: bool,
    },
    /// A reminder was created, changed, snoozed, done or cancelled, from
    /// the HUD, the CLI or by voice.
    #[serde(rename = "reminder.changed")]
    ReminderChanged {
        /// The reminder as it is now.
        reminder: Reminder,
    },
    /// The core settings changed.
    #[serde(rename = "settings.changed")]
    SettingsChanged {
        /// The new settings.
        settings: CoreSettings,
    },
    /// The update of Jarvis moved on.
    #[serde(rename = "update.state")]
    UpdateState {
        /// Where it stands.
        state: UpdateState,
    },
    /// The voice chain changed state.
    #[serde(rename = "voice.health")]
    VoiceHealth {
        /// The new state.
        health: VoiceHealth,
    },
    /// Sound levels for the orb, relayed while the HUD is visible.
    #[serde(rename = "voice.level")]
    VoiceLevel {
        /// Microphone, 0 to 100.
        input: u8,
        /// Jarvis's voice, 0 to 100.
        output: u8,
    },
    /// Jarvis asks the HUD to open a view ("Jarvis, plein écran"), from the
    /// core tool `ui.show`.
    #[serde(rename = "ui.show")]
    UiShow {
        /// The view.
        view: HudView,
    },
    /// The assistant's voice was cut or restored (EF-14), by `voice.output`
    /// or by a spoken request.
    #[serde(rename = "voice.output")]
    VoiceOutput {
        /// `false`: answers are text only.
        enabled: bool,
    },
}
