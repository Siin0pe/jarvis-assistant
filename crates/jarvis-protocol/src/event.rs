//! Events published by the core (spec §6.7).

use crate::units::Millis;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::connection::ConnectionState;
use crate::history::Exchange;
use crate::ids::{
    ConnectionId, ModelProfileId, NoticeId, PlanId, PluginId, PopupId, ToolCallId, TurnId,
};
use crate::model::ModelHealth;
use crate::model_install::ModelInstall;
use crate::notice::Notice;
use crate::permission::{PermissionRequest, ToolPlan, UserDecision};
use crate::plugin::PluginState;
use crate::popup::{PopupSurface, PrivacyNote};
use crate::settings::CoreSettings;
use crate::shortcut::ShortcutStatus;
use crate::theme::Theme;
use crate::tool::{ToolCall, ToolResult};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::upcoming::UpcomingItem;
use crate::update::UpdateState;
use crate::voice::{Lang, ListenState, VoiceHealth, VoiceMode, WakeSource};
use crate::weather::WeatherReading;

/// The `type` of every [`Event`], for checks such as the widgets' event lists.
pub const EVENT_TYPES: &[&str] = &[
    "turn.started",
    "turn.delta",
    "turn.working",
    "tool.plan",
    "tool.call",
    "tool.progress",
    "tool.result",
    "permission.request",
    "permission.decision",
    "turn.ended",
    "turn.first_word",
    "speech.state",
    "speech.sentence",
    "listen.state",
    "listen.woke",
    "listen.partial",
    "telemetry.tick",
    "plugin.state",
    "model.health",
    "profile.changed",
    "voice.output",
    "theme.changed",
    "notice",
    "notice.closed",
    "upcoming.changed",
    "weather.changed",
    "session.changed",
    "settings.changed",
    "update.state",
    "onboarding.state",
    "voice.health",
    "voice.level",
    "voice.mode",
    "ui.show",
    "shortcuts.state",
    "models.state",
    "modelsFolder.state",
    "popup.shown",
    "popup.closed",
    "connection.state",
    "connection.removed",
];

/// An event with what every component needs to join logs (ENF-10).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct EventEnvelope {
    /// Increasing number, per core run: a gap means a lost event.
    pub seq: u64,
    /// Monotonic time since the core started, in milliseconds.
    pub ts_ms: Millis,
    /// The turn it belongs to, if any.
    pub turn_id: Option<TurnId>,
    /// The event.
    pub event: Event,
}

/// Events published by the core to the HUD, the CLI and the plugins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all_fields = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub enum Event {
    /// A turn started. When another turn was running, its `turn.ended
    /// { interrupted }` comes first.
    #[serde(rename = "turn.started")]
    TurnStarted {
        /// What the user asked.
        input: UserInput,
        /// Language of the answer and of what the core says in the turn
        /// ([`Turn::lang`](crate::Turn)).
        lang: Lang,
    },
    /// New answer text.
    #[serde(rename = "turn.delta")]
    TurnDelta {
        /// Text to append.
        text: String,
    },
    /// The turn takes time: no answer text for 1.5 s, or a tool called. The
    /// orb shows it thinking, silently, until the next `turn.delta` or
    /// `turn.ended`. A slow tool's sentence may follow once, as a spoken
    /// `notice`, closed (`notice.closed`) when its call returns, the answer
    /// comes or the turn ends.
    /// An open `permission.request` card comes first: the turn
    /// then waits for the user.
    #[serde(rename = "turn.working")]
    TurnWorking,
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
        /// How long the tool ran, in milliseconds, measured by the core
        /// around the call: the HUD's chronometer, which the events'
        /// `tsMs` cannot give, since a call and its result may reach the
        /// bus together. `None` for a call that never ran.
        duration_ms: Option<Millis>,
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
    /// The user heard the turn's first word (ENF-01), measured as
    /// [`LatencyStats::first_word_ms`]. Sent once per turn, as soon as the
    /// voice starts speaking it: during the turn, or after `turn.ended`
    /// when the voice speaks once the answer is complete.
    #[serde(rename = "turn.first_word")]
    TurnFirstWord {
        /// Milliseconds from the end of the request to the first word.
        after_ms: Millis,
    },
    /// Jarvis started or stopped speaking (orb "parole" state), relayed
    /// from `tts.started` / `tts.ended`.
    #[serde(rename = "speech.state")]
    SpeechState {
        /// `true` while the assistant's voice is playing.
        speaking: bool,
    },
    /// Jarvis's voice starts saying a sentence of the turn's answer,
    /// relayed from `tts.sentence`: while the voice reads the answer, the
    /// HUD shows it up to there.
    #[serde(rename = "speech.sentence")]
    SpeechSentence {
        /// Where the sentence ends in the turn's answer, the text of its
        /// `turn.delta`s put together, in UTF-16 code units (JavaScript's
        /// `length`). `None`: the voice reads no more of the answer (it
        /// refused a sentence, the answer had nothing to read, or the turn
        /// ended without sound), whose rest shows as it comes.
        end: Option<u32>,
    },
    /// The listening state changed, including the automatic pause (EF-28).
    #[serde(rename = "listen.state")]
    ListenState {
        /// The new state.
        state: ListenState,
    },
    /// Jarvis was woken up: by the wake word or the shortcut, whether or not
    /// the listening state changed (a wake in a conversation already
    /// listening opens a new listening window and changes no state). Sent at
    /// each wake, after the `listen.state` it caused, so the HUD shows at
    /// once that Jarvis heard its name.
    #[serde(rename = "listen.woke")]
    ListenWoke {
        /// What woke it.
        source: WakeSource,
    },
    /// The request being spoken, as the voice recognizes it so far. The
    /// final request replaces it; an empty text clears it.
    #[serde(rename = "listen.partial")]
    ListenPartial {
        /// The text heard so far; empty when the utterance was abandoned.
        text: String,
    },
    /// Telemetry for the HUD (EF-13), every second while the HUD is visible
    /// (`hud.visibility`).
    #[serde(rename = "telemetry.tick")]
    TelemetryTick {
        /// VRAM used, in MiB.
        vram_used_mib: Option<crate::Mib>,
        /// VRAM available, in MiB.
        vram_total_mib: Option<crate::Mib>,
        /// GPU load, 0 to 100.
        gpu_percent: Option<f32>,
        /// The card `gpu_percent` is the load of, as its driver names it.
        /// `None` when no card is read, or when the system does not name it.
        gpu_name: Option<String>,
        /// CPU load of the whole machine since the previous tick, 0 to 100.
        /// `None` on the first tick after the HUD is shown.
        cpu_percent: Option<f32>,
        /// Generation speed in tokens per second: of the answer being
        /// written, else of the last answer.
        tokens_per_second: Option<f32>,
        /// First token of the last answer that wrote one, in milliseconds
        /// from its turn's start.
        last_first_token_ms: Option<Millis>,
        /// First word heard on the last turn, in milliseconds.
        last_first_word_ms: Option<Millis>,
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
    /// A connection to an MCP server online changed state (ADR-0102).
    #[serde(rename = "connection.state")]
    ConnectionState {
        /// The connection.
        connection_id: ConnectionId,
        /// Where it stands now.
        state: ConnectionState,
    },
    /// A connection was removed (`connection.remove`).
    #[serde(rename = "connection.removed")]
    ConnectionRemoved {
        /// The connection.
        connection_id: ConnectionId,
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
        /// The theme now in use.
        theme: Theme,
    },
    /// Something to tell the user without being asked.
    #[serde(rename = "notice")]
    Notice {
        /// The notice.
        notice: Notice,
    },
    /// A notice was closed: dismissed by the user, an action run, or
    /// cleared by its plugin (a reminder answered by voice). The HUD removes
    /// the toast.
    #[serde(rename = "notice.closed")]
    NoticeClosed {
        /// The notice.
        id: NoticeId,
    },
    /// What comes next changed (JAR-543): the HUD shows it under the clock.
    #[serde(rename = "upcoming.changed")]
    UpcomingChanged {
        /// The nearest item; `None` when nothing is to come.
        next: Option<UpcomingItem>,
    },
    /// The weather changed (JAR-542): the HUD shows it under the date.
    #[serde(rename = "weather.changed")]
    WeatherChanged {
        /// The latest reading; `None` when no plugin has one.
        reading: Option<WeatherReading>,
    },
    /// The open conversation was replaced (closed, resumed, deleted, or
    /// reopened after a failed delete): carries the new session's most
    /// recent answered exchanges, at most
    /// [`RECENT_EXCHANGES_MAX`](crate::RECENT_EXCHANGES_MAX), oldest first.
    /// Never forwarded to plugin widgets.
    #[serde(rename = "session.changed")]
    SessionChanged {
        /// The new open conversation's recent answered exchanges, empty
        /// when a new conversation starts or the open one was deleted.
        exchanges: Vec<Exchange>,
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
    /// The first-launch journey moved: published at each change and when a
    /// HUD connects (ADR-0072).
    #[serde(rename = "onboarding.state")]
    OnboardingState {
        /// Where the journey stands.
        state: crate::OnboardingState,
    },
    /// The voice chain changed state.
    #[serde(rename = "voice.health")]
    VoiceHealth {
        /// The new state.
        health: VoiceHealth,
    },
    /// Sound levels for the orb, relayed while the HUD is visible, at most
    /// 30 times a second; the core skips values it could not send in time.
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
    /// The microphone was cut, opened again, or put in push to talk
    /// (`voice.mute`, or `pushToTalk` in the settings), once the voice
    /// took the mode. A key held in the `listen` mode publishes nothing.
    #[serde(rename = "voice.mode")]
    VoiceMode {
        /// The mode in use.
        mode: VoiceMode,
    },
    /// The global shortcuts were registered at start, or one changed
    /// (`shortcut.set`): their keys and whether they work.
    #[serde(rename = "shortcuts.state")]
    ShortcutsState {
        /// Each global shortcut, in
        /// [`ShortcutAction::ALL`](crate::ShortcutAction::ALL) order.
        shortcuts: Vec<ShortcutStatus>,
    },
    /// The installation of the models moved on: a model started,
    /// progressed, ended or failed, or the whole was paused or resumed.
    /// Progress is sent at most once per second, each state change at once;
    /// the last one is kept for `status`.
    #[serde(rename = "models.state")]
    ModelsState {
        /// The installation, whole.
        install: ModelInstall,
    },
    /// The models folder or its move changed (`modelsFolder.check`,
    /// `modelsFolder.move`, `modelsFolder.cancel`).
    #[serde(rename = "modelsFolder.state")]
    ModelsFolderState {
        /// The current folder and the move's state.
        state: crate::ModelsFolderState,
    },
    /// A plugin shows a popup (ADR-0067): a surface it declares in
    /// `[[front.popups]]`, its data checked by the core. It stays open until
    /// `popup.closed`.
    #[serde(rename = "popup.shown")]
    PopupShown {
        /// The popup, to close it.
        popup_id: PopupId,
        /// The plugin that shows it.
        plugin_id: PluginId,
        /// What to draw.
        surface: PopupSurface,
        /// What the HUD says about what left the computer.
        privacy: PrivacyNote,
    },
    /// A popup is closed, by the user (`popup.close`) or by the core.
    #[serde(rename = "popup.closed")]
    PopupClosed {
        /// The popup.
        popup_id: PopupId,
    },
}

/// A view of the HUD that Jarvis can open (`ui.show`), for example on
/// "Jarvis, plein écran".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "view",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum HudView {
    /// Orb only.
    Orb,
    /// Full screen.
    Fullscreen,
    /// The settings, at a page if given: `functions`, `general`, `model`, `listening`,
    /// `permissions`, `updates` or `privacy`, the HUD's sections; the HUD
    /// opens its model section for a page it does not know.
    Settings {
        /// The page.
        page: Option<String>,
    },
    /// The history.
    History,
    /// Closes the settings or the history: back to the full screen or the
    /// orb, the one they were opened from; nothing on another screen.
    Back,
    /// A plugin's widget.
    Widget {
        /// The plugin.
        plugin_id: PluginId,
        /// The widget.
        widget_id: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hud_view_opens_a_plugin_widget_or_a_settings_page() {
        let widget = HudView::Widget {
            plugin_id: PluginId::new("jarvis.mail"),
            widget_id: "inbox".into(),
        };
        assert_eq!(
            serde_json::to_value(&widget).unwrap(),
            serde_json::json!({
                "view": "widget",
                "pluginId": "jarvis.mail",
                "widgetId": "inbox",
            })
        );
        let settings = HudView::Settings {
            page: Some("model".into()),
        };
        assert_eq!(
            serde_json::to_value(&settings).unwrap(),
            serde_json::json!({ "view": "settings", "page": "model" })
        );
    }
}
