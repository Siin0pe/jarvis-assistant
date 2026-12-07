//! Commands sent to the core by the HUD (Tauri IPC) and the CLI (named pipe,
//! framed by [`PipeFrame`](crate::PipeFrame)), and their answers.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{
    MemoryId, ModelProfileId, NoticeId, PlanId, PluginId, SessionId, ToolCallId, TurnId,
};
use crate::memory::MemoryItem;
use crate::model::{ModelHealth, ModelProfile};
use crate::permission::{PermissionRequest, PermissionSettings, UserDecision};
use std::collections::BTreeMap;

use crate::history::{HistoryCursor, PageSize, SessionSummary};
use crate::notice::Notice;
use crate::plugin::{PluginInfo, SettingValue};
use crate::settings::{AudioDevice, CoreSettings};
use crate::shortcut::{ShortcutAction, ShortcutStatus};
use crate::theme::Theme;
use crate::turn::Session;
use crate::update::UpdateState;
use crate::voice::{ListenState, VoiceHealth, VoiceMode};

mod name;

/// Commands accepted by the core (spec §6.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
// Unknown fields are refused (ADR-0007 §6). ts-rs does not read
// `deny_unknown_fields` on an enum (`no-serde-warnings` keeps it quiet);
// serde applies it, except on unit variants (`status`…), whose extra fields
// are ignored: they carry no data, so nothing can be smuggled through them.
#[serde(tag = "type", rename_all_fields = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub enum Command {
    /// Current state of the core (EF-16 `jarvis status`, HUD reload).
    #[serde(rename = "status")]
    Status,
    /// Start a turn (EF-02, EF-16). While a turn runs, it is interrupted
    /// first and the new one continues the same session, as a spoken request
    /// does: the user is never told to wait. While a card is open, "oui" or
    /// "non" answers it instead (reply `accepted`), as when said aloud. While
    /// a turn runs, a "oui" or "non" that answers nothing (no card open, or
    /// a "oui" to a card that names untrusted sources, ADR-0030) is refused
    /// with `invalid_argument`, its reason for the user, and the turn goes on.
    ///
    /// Only typed text: the core builds the other [`UserInput`](crate::UserInput) sources
    /// itself (voice from `voice.final`, action from `tool.run`, notice
    /// from a plugin), so the HUD or the CLI can never pass a request off
    /// as a plugin's or as Jarvis's own words (ADR-0007 §6).
    #[serde(rename = "turn.submit")]
    TurnSubmit {
        /// The request, as typed.
        text: String,
    },
    /// Stop a turn (EF-05): the model request, the running tools (MCP
    /// `notifications/cancelled`) and the speech. `turn.ended { interrupted }`
    /// follows within 200 ms (spec §6.2). Accepted for a turn that already ended, so a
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
    /// Use a theme: a plugin's colors or the Jarvis ones, dark or light;
    /// `theme.changed` follows.
    #[serde(rename = "theme.select")]
    ThemeSelect {
        /// The theme.
        theme: Theme,
    },
    /// The user closed a notice, or the HUD ran one of its actions.
    #[serde(rename = "notice.dismiss")]
    NoticeDismiss {
        /// The notice.
        id: NoticeId,
    },
    /// Read the core settings.
    #[serde(rename = "settings.get")]
    SettingsGet,
    /// Replace the core settings; `settings.changed` follows.
    #[serde(rename = "settings.update")]
    SettingsUpdate {
        /// The new settings, with the revision they were read at. Boxed:
        /// the largest command by far, it would make every `Command` as big.
        settings: Box<CoreSettings>,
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
        /// Text searched in each session's preview only: the first 120
        /// characters of its first request, case-insensitive for ASCII.
        /// Later requests and the answers are not searched (ADR-0012).
        query: Option<String>,
        /// `None` for the first page; then the `next` of the previous answer.
        after: Option<HistoryCursor>,
        /// Page size, 1 to [`HISTORY_PAGE_MAX`](crate::HISTORY_PAGE_MAX):
        /// another number is refused when the command is read.
        limit: PageSize,
    },
    /// Read one past conversation (EF-15).
    #[serde(rename = "history.get")]
    HistoryGet {
        /// The session.
        session_id: SessionId,
    },
    /// Continue a past conversation (EF-15): the running turn ends, the
    /// conversation open is closed as `listen.stop` closes it, and
    /// `session_id` becomes the open one; the next request's turn reads its
    /// turns as history. The conversation already open is left as it is.
    #[serde(rename = "history.resume")]
    HistoryResume {
        /// The session.
        session_id: SessionId,
    },
    /// Delete a past conversation and its turns (EF-15). The open one is
    /// closed first, as `listen.stop` closes it; the memory items it taught
    /// stay, with no source.
    #[serde(rename = "history.delete")]
    HistoryDelete {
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
    /// The global shortcuts, their keys and whether they work (JAR-109).
    #[serde(rename = "shortcut.list")]
    ShortcutList,
    /// Give a global shortcut new keys, at once, without a restart. The new
    /// keys are registered first: when the system refuses them, the old
    /// ones stay active. Accepted keys are recorded in `config.toml`;
    /// `shortcuts.state` follows.
    #[serde(rename = "shortcut.set")]
    ShortcutSet {
        /// The shortcut.
        action: ShortcutAction,
        /// Its new keys, as in [`Shortcuts`](crate::Shortcuts).
        keys: String,
    },
}

/// The core's answer to a command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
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
        /// Where the next page starts, to send back as `after`; `None` when
        /// no older session remains.
        next: Option<HistoryCursor>,
    },
    /// Answer to `history.get`.
    Session {
        /// The full conversation.
        session: Session,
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
        /// Jarvis's data folder, canonical: always refused (ADR-0028), so not
        /// one of `settings`' folders; shown by the settings (JAR-155).
        data_folder: String,
    },
    /// Answer to `shortcut.list`.
    Shortcuts {
        /// Each global shortcut, in [`ShortcutAction::ALL`] order.
        shortcuts: Vec<ShortcutStatus>,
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
    rename_all_fields = "camelCase",
    deny_unknown_fields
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
    /// No such session in the history.
    #[error("unknown session {session_id}")]
    UnknownSession {
        /// The session.
        session_id: SessionId,
    },
    /// The history cannot be read or changed (`history.list`,
    /// `history.get`, `history.resume`, `history.delete`): the database
    /// failed. The reason is in the log, not here.
    #[error("the history cannot be read or changed")]
    HistoryUnavailable,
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
    /// `shortcut.set`: the keys cannot be read, or would be taken from
    /// every text typed (see `ShortcutState::Invalid`). The old keys stay
    /// active.
    #[error("invalid shortcut keys {keys}")]
    ShortcutInvalid {
        /// The keys refused.
        keys: String,
    },
    /// `shortcut.set`: the system refused the keys (another application
    /// holds them). The old keys stay active.
    #[error("shortcut keys {keys} refused by the system")]
    ShortcutRefused {
        /// The keys refused.
        keys: String,
    },
    /// `shortcut.set`: another shortcut of Jarvis has these keys. The old
    /// keys stay active.
    #[error("shortcut keys {keys} already used by {}", action.as_str())]
    ShortcutInUse {
        /// The keys refused.
        keys: String,
        /// The shortcut that has them.
        action: ShortcutAction,
    },
    /// `shortcut.set`: this session gives no global shortcut to an
    /// application (a Wayland session, no X server).
    #[error("no global shortcut in this session")]
    ShortcutsUnavailable,
    /// The model server is not ready (starting, down): see `model.health`.
    #[error("the model is not ready")]
    ModelUnavailable,
    /// No service of the core handles this command yet: its feature is
    /// still to build (memory JAR-10, plugins JAR-7, settings, updates
    /// JAR-36). Never a pretended success.
    #[error("{command} is not available yet")]
    Unavailable {
        /// The command's `type`, as `memory.list`.
        command: String,
    },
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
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
    /// The theme in use.
    pub theme: Theme,
    /// Voice chain state; `None` until the voice reported one, while it
    /// starts.
    pub voice: Option<VoiceHealth>,
    /// Where the update stands; `None` until an update service reports
    /// (JAR-36): no check has run.
    pub update: Option<UpdateState>,
    /// Notices shown and not yet dismissed.
    pub notices: Vec<Notice>,
    /// Jarvis's voice plays (`speech.state`).
    pub speaking: bool,
}
