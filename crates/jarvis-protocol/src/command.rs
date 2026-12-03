//! Commands sent to the core by the HUD (Tauri IPC) and the CLI (named pipe).
//!
//! Named pipe framing: one [`PipeFrame`] JSON value per line. Each side first
//! sends `hello`; when the versions differ the core answers a `reply` with id
//! 0 and `rejected { version_mismatch }`, then closes. The client then sends
//! `request`s with increasing ids; the core answers each with a `reply`
//! carrying the same id, and sends `event`s as they happen.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::PROTOCOL_VERSION;
use crate::event::EventEnvelope;
use crate::ids::{
    MemoryId, ModelProfileId, PlanId, PluginId, ReminderId, SessionId, ToolCallId, TurnId,
};
use crate::memory::MemoryItem;
use crate::model::{ModelHealth, ModelProfile};
use crate::permission::{PermissionRequest, PermissionSettings, UserDecision};
use std::collections::BTreeMap;

use crate::plugin::{PluginInfo, SettingValue};
use crate::reminder::{Reminder, ReminderDraft};
use crate::settings::{AudioDevice, CoreSettings, UpdateState};
use crate::turn::{Session, SessionSummary, UserInput};
use crate::voice::{ListenState, VoiceHealth, VoiceMode};

/// Most sessions returned by one `history.list`.
pub const HISTORY_PAGE_MAX: u32 = 100;

/// Commands accepted by the core (spec §6.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Command {
    /// Current state of the core (EF-16 `jarvis status`, HUD reload).
    #[serde(rename = "status")]
    Status,
    /// Start a turn (EF-02, EF-16). While a turn runs, it is interrupted
    /// first and the new one continues the same session, as a spoken request
    /// does: the user is never told to wait. While a card is open, "oui" or
    /// "non" answers it instead (reply `accepted`), as when said aloud.
    #[serde(rename = "turn.submit")]
    TurnSubmit {
        /// The request.
        input: UserInput,
    },
    /// Stop a turn (EF-05): the model request, the running tools (MCP
    /// `notifications/cancelled`) and the speech. `turn.ended { interrupted }`
    /// follows within 500 ms. Accepted for a turn that already ended, so a
    /// click racing the end is not an error.
    #[serde(rename = "turn.interrupt")]
    TurnInterrupt {
        /// The turn to stop.
        turn_id: TurnId,
    },
    /// Answer a validation card (EF-07). Accepted and ignored when the
    /// card was already closed (answered elsewhere, turn ended).
    #[serde(rename = "permission.decide")]
    PermissionDecide {
        /// The plan of the card.
        plan_id: PlanId,
        /// The answer.
        decision: UserDecision,
        /// With `allow_once` or `always_allow`: calls to refuse while the
        /// others run.
        #[serde(default)]
        rejected: Vec<ToolCallId>,
    },
    /// List the model profiles, for the model picker.
    #[serde(rename = "profile.list")]
    ProfileList,
    /// Switch the model profile without restart (EF-12).
    #[serde(rename = "profile.select")]
    ProfileSelect {
        /// The profile to use.
        profile: ModelProfileId,
    },
    /// List the built-in plugins with their surfaces, rights and state (EF-11).
    #[serde(rename = "plugin.list")]
    PluginList,
    /// Enable a plugin without restart (EF-10).
    #[serde(rename = "plugin.enable")]
    PluginEnable {
        /// The plugin.
        plugin_id: PluginId,
    },
    /// Disable a plugin without restart (EF-10).
    #[serde(rename = "plugin.disable")]
    PluginDisable {
        /// The plugin.
        plugin_id: PluginId,
    },
    /// Start listening, as the shortcut does (EF-01); resumes a paused
    /// conversation (EF-26).
    #[serde(rename = "listen.wake")]
    ListenWake,
    /// Stop listening and keep the conversation (EF-26).
    #[serde(rename = "listen.pause")]
    ListenPause,
    /// Stop listening and close the conversation (EF-27).
    #[serde(rename = "listen.stop")]
    ListenStop,
    /// List the memory items (EF-29).
    #[serde(rename = "memory.list")]
    MemoryList,
    /// Erase one memory item.
    #[serde(rename = "memory.forget")]
    MemoryForget {
        /// The item.
        id: MemoryId,
    },
    /// Erase the whole memory.
    #[serde(rename = "memory.clear")]
    MemoryClear,
    /// Change how the microphone is used.
    #[serde(rename = "voice.set_mode")]
    VoiceSetMode {
        /// The new mode.
        mode: VoiceMode,
    },
    /// Push-to-talk key pressed or released, in `ptt` mode.
    #[serde(rename = "voice.ptt")]
    VoicePtt {
        /// `true` on press, `false` on release.
        pressed: bool,
    },
    /// Run one tool of a plugin without asking the model: a widget button
    /// or a radial menu entry. Starts a turn (`UserInput::Action`); the call
    /// is announced and validated like any other. Sent by the HUD's
    /// `WidgetHost`, which sets `pluginId` itself: the tool must belong to it.
    #[serde(rename = "tool.run")]
    ToolRun {
        /// The plugin that owns the button.
        plugin_id: PluginId,
        /// The tool, listed in the plugin's `[engine] tools`.
        tool: String,
        /// Its arguments.
        arguments: serde_json::Value,
        /// Label of the button or entry, kept as the turn's input.
        label: String,
    },
    /// Read a plugin's settings, for its settings screen.
    #[serde(rename = "plugin.settings")]
    PluginSettings {
        /// The plugin.
        plugin_id: PluginId,
    },
    /// Change a plugin's settings; `null` removes a value. Checked against
    /// the manifest's `[[settings]]`; the plugin restarts if it runs.
    #[serde(rename = "plugin.configure")]
    PluginConfigure {
        /// The plugin.
        plugin_id: PluginId,
        /// Values by key.
        values: BTreeMap<String, Option<SettingValue>>,
    },
    /// Use a plugin's theme, or `null` for the Jarvis theme.
    #[serde(rename = "theme.select")]
    ThemeSelect {
        /// The plugin whose `[interface] tokens` apply.
        plugin_id: Option<PluginId>,
    },
    /// The reminders, next first.
    #[serde(rename = "reminder.list")]
    ReminderList {
        /// Also the done and cancelled ones.
        #[serde(default)]
        include_ended: bool,
    },
    /// Create a reminder; reply `reminder`.
    #[serde(rename = "reminder.create")]
    ReminderCreate {
        /// The reminder.
        draft: ReminderDraft,
    },
    /// Replace a reminder's text, date, repetition and voice; reply
    /// `reminder`.
    #[serde(rename = "reminder.update")]
    ReminderUpdate {
        /// The reminder.
        id: ReminderId,
        /// What it becomes.
        draft: ReminderDraft,
    },
    /// "C'est fait": a one-off reminder is done, a repeating one moves to
    /// its next date.
    #[serde(rename = "reminder.done")]
    ReminderDone {
        /// The reminder.
        id: ReminderId,
    },
    /// "Plus tard": ring again in a while.
    #[serde(rename = "reminder.snooze")]
    ReminderSnooze {
        /// The reminder.
        id: ReminderId,
        /// Minutes, 1 to 1 440; the HUD offers 10.
        minutes: u32,
    },
    /// Cancel a reminder, or a whole repeating series.
    #[serde(rename = "reminder.cancel")]
    ReminderCancel {
        /// The reminder.
        id: ReminderId,
    },
    /// Read the core settings.
    #[serde(rename = "settings.get")]
    SettingsGet,
    /// Replace the core settings; `settings.changed` follows.
    #[serde(rename = "settings.update")]
    SettingsUpdate {
        /// The new settings, with the revision they were read at.
        settings: CoreSettings,
    },
    /// The microphones, for the settings.
    #[serde(rename = "audio.devices")]
    AudioDevices,
    /// Check for an update now.
    #[serde(rename = "update.check")]
    UpdateCheck,
    /// Restart on the downloaded update: now, or as soon as the running
    /// turn ends.
    #[serde(rename = "update.install")]
    UpdateInstall,
    /// The HUD window was shown or hidden: telemetry and sound levels are
    /// sent only while it is visible (EF-13, ENF-02).
    #[serde(rename = "hud.visibility")]
    HudVisibility {
        /// `true` when visible.
        visible: bool,
    },
    /// Stop the sentence being spoken, and the rest of this answer's speech,
    /// without stopping the turn: the text keeps coming in the HUD.
    #[serde(rename = "speech.stop")]
    SpeechStop,
    /// Cut or restore the assistant's voice (EF-14).
    #[serde(rename = "voice.output")]
    VoiceOutput {
        /// `false`: answers are text only.
        enabled: bool,
    },
    /// List past conversations, newest first (EF-15).
    #[serde(rename = "history.list")]
    HistoryList {
        /// Words to search in the requests and answers.
        query: Option<String>,
        /// Only sessions active before this time (ms since the Unix epoch), for paging.
        before_ms: Option<u64>,
        /// Page size, 1 to [`HISTORY_PAGE_MAX`].
        limit: u32,
    },
    /// Read one past conversation (EF-15).
    #[serde(rename = "history.get")]
    HistoryGet {
        /// The session.
        session_id: SessionId,
    },
    /// Read the permission settings.
    #[serde(rename = "permission.settings")]
    PermissionSettings,
    /// Replace the permission settings.
    #[serde(rename = "permission.update")]
    PermissionUpdate {
        /// The new settings, validated by the core.
        settings: PermissionSettings,
    },
}

/// The core's answer to a command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum CommandOutcome {
    /// Done, or started; progress follows as events.
    Accepted,
    /// `turn.submit` created this turn.
    TurnStarted {
        /// The new turn.
        turn_id: TurnId,
    },
    /// Answer to `status`.
    Status {
        /// The state.
        core: CoreStatus,
    },
    /// Answer to `profile.list`.
    Profiles {
        /// The profiles.
        profiles: Vec<ModelProfile>,
        /// The active one.
        active: ModelProfileId,
    },
    /// Answer to `plugin.list`.
    Plugins {
        /// The built-in plugins.
        plugins: Vec<PluginInfo>,
    },
    /// Answer to `memory.list`.
    Memory {
        /// The memory items, newest first.
        items: Vec<MemoryItem>,
    },
    /// Answer to `history.list`.
    Sessions {
        /// One page of sessions, newest first.
        sessions: Vec<SessionSummary>,
        /// `true` when older sessions remain.
        more: bool,
    },
    /// Answer to `history.get`.
    Session {
        /// The full conversation.
        session: Session,
    },
    /// Answer to `reminder.list`.
    Reminders {
        /// The reminders, next first.
        reminders: Vec<Reminder>,
    },
    /// Answer to `reminder.create` and `reminder.update`.
    Reminder {
        /// The reminder as stored.
        reminder: Reminder,
    },
    /// Answer to `settings.get`.
    Settings {
        /// Current settings.
        settings: CoreSettings,
    },
    /// Answer to `audio.devices`.
    AudioDevices {
        /// The microphones.
        devices: Vec<AudioDevice>,
    },
    /// Answer to `plugin.settings`.
    PluginSettings {
        /// Values set or defaulted, by key; secrets never appear here.
        values: BTreeMap<String, SettingValue>,
        /// Keys of the secrets that are set.
        secrets_set: Vec<String>,
    },
    /// Answer to `permission.settings`.
    PermissionSettings {
        /// Current settings.
        settings: PermissionSettings,
    },
    /// Refused.
    Rejected {
        /// Why.
        error: CommandError,
    },
}

/// Why a command was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[serde(
    tag = "code",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum CommandError {
    /// The core never issued this turn.
    #[error("unknown turn {turn_id}")]
    UnknownTurn {
        /// The turn.
        turn_id: TurnId,
    },
    /// The core never issued this plan.
    #[error("unknown plan {plan_id}")]
    UnknownPlan {
        /// The plan.
        plan_id: PlanId,
    },
    /// `rejected` names a call that is not in the card.
    #[error("call {call_id} is not in the card")]
    UnknownToolCall {
        /// The call.
        call_id: ToolCallId,
    },
    /// No such model profile.
    #[error("unknown model profile {profile}")]
    UnknownProfile {
        /// The profile.
        profile: ModelProfileId,
    },
    /// No such plugin.
    #[error("unknown plugin {plugin_id}")]
    UnknownPlugin {
        /// The plugin.
        plugin_id: PluginId,
    },
    /// No such memory item.
    #[error("unknown memory item {id}")]
    UnknownMemoryItem {
        /// The item.
        id: MemoryId,
    },
    /// No such reminder, or it already ended.
    #[error("unknown reminder {id}")]
    UnknownReminder {
        /// The reminder.
        id: ReminderId,
    },
    /// No such session in the history.
    #[error("unknown session {session_id}")]
    UnknownSession {
        /// The session.
        session_id: SessionId,
    },
    /// An argument is out of range or the settings break a rule.
    #[error("invalid argument: {reason}")]
    InvalidArgument {
        /// What is wrong, for the user.
        reason: String,
    },
    /// `permission.update` or `settings.update` was based on an old
    /// revision: read again and retry.
    #[error("settings changed meanwhile (revision {current})")]
    Conflict {
        /// The core's current revision.
        current: u32,
    },
    /// The model server is not ready (starting, down): see `model.health`.
    #[error("the model is not ready")]
    ModelUnavailable,
    /// The client speaks another protocol version.
    #[error("protocol version {got}, expected {expected}")]
    VersionMismatch {
        /// Version of the core.
        expected: u32,
        /// Version of the client.
        got: u32,
    },
}

/// Snapshot of the core, so a client can rebuild its state at any time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CoreStatus {
    /// Listening state.
    pub listen: ListenState,
    /// Microphone mode.
    pub voice_mode: VoiceMode,
    /// `false` when the assistant's voice is cut (EF-14).
    pub voice_output: bool,
    /// Current conversation, if any.
    pub session_id: Option<SessionId>,
    /// Running turn, if any.
    pub active_turn: Option<TurnId>,
    /// Validation cards waiting for an answer.
    pub pending_requests: Vec<PermissionRequest>,
    /// Active model profile.
    pub profile: ModelProfileId,
    /// Model server state.
    pub model: ModelHealth,
    /// Plugin whose theme is used, `None` for the Jarvis theme.
    pub theme: Option<PluginId>,
    /// Voice chain state.
    pub voice: VoiceHealth,
    /// Reminders ringing, not yet answered.
    pub ringing: Vec<Reminder>,
    /// Where the update stands.
    pub update: UpdateState,
}

/// One line on the named pipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum PipeFrame {
    /// First frame, both directions.
    Hello {
        /// [`PROTOCOL_VERSION`] of the sender.
        protocol_version: u32,
    },
    /// Client to core.
    Request {
        /// Chosen by the client, increasing from 1.
        id: u32,
        /// The command.
        command: Command,
    },
    /// Core to client: the answer to the request with the same id.
    Reply {
        /// The request's id, 0 for a refused `hello`.
        id: u32,
        /// The answer.
        outcome: CommandOutcome,
    },
    /// Core to client.
    Event {
        /// The event.
        envelope: EventEnvelope,
    },
}

/// First message on a named pipe connection, in both directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Hello {
    /// [`PROTOCOL_VERSION`] of the sender.
    pub protocol_version: u32,
}

impl Default for Hello {
    fn default() -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
        }
    }
}

/// Checks a peer's [`Hello`] against this build.
pub fn check_version(peer: Hello) -> Result<(), CommandError> {
    if peer.protocol_version == PROTOCOL_VERSION {
        Ok(())
    } else {
        Err(CommandError::VersionMismatch {
            expected: PROTOCOL_VERSION,
            got: peer.protocol_version,
        })
    }
}
