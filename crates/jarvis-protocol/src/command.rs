//! Commands sent to the core by the HUD (Tauri IPC) and the CLI (named pipe,
//! framed by [`PipeFrame`](crate::PipeFrame)), and their answers.

use std::collections::BTreeMap;

use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::attachment::AttachedFiles;
use crate::connection::{
    ConnectionArgument, ConnectionCommand, ConnectionEnvVariable, ConnectionText, ConnectionUrl,
};
use crate::folder::JarvisFolder;
use crate::history::{HistoryCursor, PageSize};
use crate::ids::{
    AccountId, ConnectionId, MemoryId, ModelProfileId, NoticeId, PlanId, PluginId, SessionId,
    ToolCallId, TurnId,
};
use crate::memory::MemoryCursor;
use crate::onboarding::OnboardingStep;
use crate::permission::{PermissionSettings, UserDecision};
use crate::plugin::SettingValue;
use crate::settings::CoreSettings;
use crate::shortcut::ShortcutAction;
use crate::theme::Theme;
use crate::voice::Lang;

mod error;
mod outcome;
mod screen;
mod status;
mod typed;

pub use error::CommandError;
pub use outcome::CommandOutcome;
pub use screen::HudScreen;
pub use status::CoreStatus;

/// Commands accepted by the core (spec §6.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, WireName)]
// `name()`: the command's `type` on the wire (`memory.list`), read from each variant's `rename`;
// it names a command in an error or a log line without its arguments, which may be private.
#[wire_name(get = "name")]
// Unknown fields are refused (ADR-0007 §6). ts-rs does not read `deny_unknown_fields` on an enum
// (`no-serde-warnings` keeps it quiet); serde applies it, except on unit variants (`status`…),
// whose extra fields are ignored: they carry no data, so nothing can be smuggled through them.
#[serde(tag = "type", rename_all_fields = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub enum Command {
    /// Current state of the core (EF-16 `jarvis status`, HUD reload).
    #[serde(rename = "status")]
    Status,
    /// Start a turn (EF-02, EF-16). While a turn runs, it is interrupted first and the new one
    /// continues the same session, as a spoken request does: the user is never told to wait. While
    /// a card is open, "oui" or "non" answers it instead (reply `accepted`), as when said aloud.
    /// While a turn runs, a "oui" or "non" that answers nothing (no card open, or a "oui" to a
    /// card that names untrusted sources, ADR-0030) is refused with `invalid_argument`, its reason
    /// for the user, and the turn goes on.
    ///
    /// Only typed text and the paths of files: the core builds the other
    /// [`UserInput`](crate::UserInput) sources itself (voice from `voice.final`, action from
    /// `tool.run`, notice from a plugin), so the HUD or the CLI can never pass a request off as a
    /// plugin's or as Jarvis's own words (ADR-0007 §6).
    #[serde(rename = "turn.submit")]
    TurnSubmit {
        /// The request, as typed; empty when files are sent alone.
        text: String,
        /// The files the user attached, their paths alone; `null` for none. A request with files
        /// always starts a turn, its text never answers a card.
        #[serde(deserialize_with = "crate::required::option")]
        attachments: Option<AttachedFiles>,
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
    /// Use a GGUF file the user chose on their disk as the language model:
    /// the core checks it is a GGUF model, keeps it where it is
    /// and records a profile for it, answered with `profile_added`
    /// ([`CommandOutcome::ProfileAdded`]),
    /// including whether the file exceeds what the card holds.
    /// `profile.select` then chooses it; the journey never writes a choice
    /// here.
    #[serde(rename = "profile.add")]
    ProfileAdd {
        /// The file, as the file picker gave it: an absolute path.
        path: String,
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
    /// Start listening (EF-01, EF-26); while Jarvis speaks, silences him
    /// first and interrupts the turn unless a card waits. Refused
    /// (`microphone_closed`) while cut or in push to talk.
    #[serde(rename = "listen.wake")]
    ListenWake,
    /// Stop listening and keep the conversation (EF-26).
    #[serde(rename = "listen.pause")]
    ListenPause,
    /// Stop listening and close the conversation (EF-27).
    #[serde(rename = "listen.stop")]
    ListenStop,
    /// One page of the memory items, newest first (EF-29).
    #[serde(rename = "memory.list")]
    MemoryList {
        /// `None` for the first page; then the `next` of the previous answer.
        #[serde(deserialize_with = "crate::required::option")]
        after: Option<MemoryCursor>,
        /// Page size, 1 to [`HISTORY_PAGE_MAX`](crate::HISTORY_PAGE_MAX):
        /// another number is refused when the command is read.
        limit: PageSize,
    },
    /// Erase one memory item.
    #[serde(rename = "memory.forget")]
    MemoryForget {
        /// The item.
        id: MemoryId,
    },
    /// Correct the text of one memory item in place: same item, date, kind
    /// and source. The text takes the limits of a new item.
    #[serde(rename = "memory.update")]
    MemoryUpdate {
        /// The item.
        id: MemoryId,
        /// Its new text.
        content: String,
    },
    /// Erase the whole memory.
    #[serde(rename = "memory.clear")]
    MemoryClear,
    /// Cut the microphone, or open it again. The core knows the mode it
    /// opens in: `CoreSettings::push_to_talk` says it.
    #[serde(rename = "voice.mute")]
    VoiceMute {
        /// `true`: Jarvis hears nothing, his name included.
        muted: bool,
    },
    /// Push-to-talk key pressed or released, in `listen` and `ptt` modes; a
    /// press is refused (`microphone_closed`) while the microphone is cut.
    #[serde(rename = "voice.ptt")]
    VoicePtt {
        /// `true` on press, `false` on release.
        pressed: bool,
    },
    /// Run one tool of a plugin without the model (a window, a button). A
    /// read the gate lets run unseen runs outside any turn and answers
    /// [`CommandOutcome::ToolAnswered`]; any other call starts a turn
    /// (`UserInput::Action`), judged by the gate like any call. The HUD
    /// sets `pluginId` itself: the tool must belong to it (ADR-0093).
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
    /// The voices of speech synthesis `models.lock` lists, downloaded or
    /// not, for the settings.
    #[serde(rename = "voice.list")]
    VoiceList,
    /// Says a short sentence, in `lang`, with the voice chosen for it: the
    /// settings' « Tester la voix ». Under an id of its own, never
    /// a turn's; refused while a turn runs, which it would talk over. Said
    /// even with the voice cut (`voiceOutput` false): the user asked to
    /// hear it.
    #[serde(rename = "voice.test")]
    VoiceTest {
        /// The language whose voice is tested.
        lang: Lang,
    },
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
    /// Open a screen of the HUD, as « Jarvis, plein écran » does: the core
    /// publishes it as `ui.show`, which the HUD follows (the tray
    /// icon's menu). Flat fields, not a [`HudView`](crate::HudView): an
    /// internally tagged enum's unit variant takes any field, and a plugin's
    /// window is not the user's to open from here.
    #[serde(rename = "hud.show")]
    HudShow {
        /// The screen.
        screen: HudScreen,
        /// The settings' page; refused with another screen.
        #[serde(deserialize_with = "crate::required::option")]
        page: Option<String>,
    },
    /// Stop the sentence being spoken, and the rest of this answer's speech,
    /// without stopping the turn: the text keeps coming in the HUD.
    #[serde(rename = "speech.stop")]
    SpeechStop,
    /// « Arrêter »: silence Jarvis, stop the turn that runs, if any, then
    /// pause listening and keep the conversation, as one command (EF-05,
    /// EF-26). At rest there is nothing to pause. Never refused.
    #[serde(rename = "conversation.suspend")]
    ConversationSuspend,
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
        #[serde(deserialize_with = "crate::required::option")]
        query: Option<String>,
        /// `None` for the first page; then the `next` of the previous answer.
        #[serde(deserialize_with = "crate::required::option")]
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
    /// The global shortcuts, their keys and whether they work.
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
    /// Download the models Jarvis still needs (`models.lock`):
    /// starts the installation, resumes it after `models.pause`, or tries
    /// the failed models again, from the bytes kept. Accepted and ignored
    /// while it runs or once every model is installed; `models.state`
    /// follows each change.
    #[serde(rename = "models.download")]
    ModelsDownload,
    /// Pause the models' download: it stops at once, keeps the bytes
    /// received (`models.state` says `paused`); ignored when idle.
    #[serde(rename = "models.pause")]
    ModelsPause,
    /// Read where the models live and, when `folder` is given, check that
    /// moving them there would work. Answers `ModelsFolderCheck`.
    #[serde(rename = "modelsFolder.check")]
    ModelsFolderCheck {
        /// A folder the user chose to check, or `None` for the current
        /// folder alone.
        #[serde(deserialize_with = "crate::required::option")]
        folder: Option<String>,
    },
    /// Move the models into `folder` (`None`: the default `<data>/models/`),
    /// or switch to another folder when the chosen disk is absent, and
    /// record the choice once every copy is verified; `modelsFolder.state`
    /// follows each step and Jarvis restarts on the new folder.
    #[serde(rename = "modelsFolder.move")]
    ModelsFolderMove {
        /// The folder the user chose, `None` to return to the default.
        #[serde(deserialize_with = "crate::required::option")]
        folder: Option<String>,
    },
    /// Stop the move under way; the current folder stays in use and intact.
    #[serde(rename = "modelsFolder.cancel")]
    ModelsFolderCancel,
    /// Whether Jarvis starts with the computer, and whether to ask the user.
    #[serde(rename = "autostart.get")]
    AutostartGet,
    /// Start Jarvis with the computer, hidden in the notification area, or
    /// stop doing so. A « no » is always remembered, a « yes » once the
    /// system took it, so the user is not asked again. Answered with the
    /// system's state once changed.
    #[serde(rename = "autostart.set")]
    AutostartSet {
        /// `true` to start with the computer.
        enabled: bool,
    },
    /// The computer's screens, and the sizes Jarvis can take on each, for
    /// the settings « Affichage » (ADR-0136).
    #[serde(rename = "display.screens")]
    DisplayScreens,
    /// Where the first-launch journey stands (ADR-0072).
    #[serde(rename = "onboarding.get")]
    OnboardingGet,
    /// Moves the journey: back at any time, forward one step when accepted.
    /// Leaving the folder step for the first time, or the model step, is
    /// refused (`models_folder_refused`) while the models' disk has no room.
    #[serde(rename = "onboarding.go")]
    OnboardingGo {
        /// The step to go to.
        step: OnboardingStep,
    },
    /// Ends the journey: from its last step, or from any step when relaunched.
    #[serde(rename = "onboarding.finish")]
    OnboardingFinish,
    /// Opens the journey again at its first step, writing nothing.
    #[serde(rename = "onboarding.restart")]
    OnboardingRestart,
    /// Records the models folder picked on the first launch
    /// (`modelsFolder`, ADR-0128) after checking it can hold the downloads.
    /// Answered with the updated journey state when the folder changed,
    /// `accepted` when it is the one already in use.
    #[serde(rename = "onboarding.models_folder")]
    OnboardingModelsFolder {
        /// The folder the user picked, absolute.
        folder: String,
    },
    /// Opens one of Jarvis's folders in the system's file manager.
    #[serde(rename = "folder.open")]
    FolderOpen {
        /// Which folder.
        folder: JarvisFolder,
    },
    /// List the connections to MCP servers online (ADR-0102), each with
    /// where it stands.
    #[serde(rename = "connection.list")]
    ConnectionList,
    /// List the catalogue (ADR-0104): the servers online Jarvis knows,
    /// each with what it can read and change and how its sign-in works.
    #[serde(rename = "connection.catalogue")]
    ConnectionCatalogue,
    /// Read what a server publishes about its sign-in, before adding it:
    /// its authorization server, its scopes, how Jarvis would register.
    /// Signs in to nothing and records nothing.
    #[serde(rename = "connection.inspect")]
    ConnectionInspect {
        /// The address of its MCP endpoint.
        url: ConnectionUrl,
    },
    /// Look for a service's MCP server (ADR-0140): Jarvis's catalogue, then
    /// the public registry, which receives the service's name alone. Each
    /// server is asked in MCP before it is given; nothing is recorded and no
    /// browser opens.
    #[serde(rename = "connection.search")]
    ConnectionSearch {
        /// The service's name (« Notion »).
        service: ConnectionText,
    },
    /// Stop every `connection.search` under way; each answers `cancelled`.
    #[serde(rename = "connection.search_cancel")]
    ConnectionSearchCancel,
    /// Record a connection, disconnected; `connection.state` follows.
    /// Refused when a connection already has this address.
    #[serde(rename = "connection.add")]
    ConnectionAdd {
        /// Its name, as the user knows it.
        name: ConnectionText,
        /// The address of its MCP endpoint.
        url: ConnectionUrl,
        /// Who publishes the server, when known.
        #[serde(deserialize_with = "crate::required::option")]
        publisher: Option<ConnectionText>,
    },
    /// Record a local MCP server, disconnected; `connection.state` follows.
    /// The user first confirms the exact command in a native dialog; a
    /// refusal or no dialog records nothing. Refused when a local connection
    /// already runs the same program with the same arguments. Its variable
    /// values go to the credential store, its record keeps their names only.
    #[serde(rename = "connection.add_local")]
    ConnectionAddLocal {
        /// Its name, as the user knows it.
        name: ConnectionText,
        /// The program, looked up in `PATH` or given as a path.
        command: ConnectionCommand,
        /// The arguments given to the program.
        args: Vec<ConnectionArgument>,
        /// The environment variables: names to the record, values to the
        /// credential store.
        env: Vec<ConnectionEnvVariable>,
    },
    /// Connect: with the tokens kept, else after a sign-in in the browser.
    /// Answered at once; `connection.state` follows each step
    /// (`authorizing`, `connecting`, then `connected` or `failed`).
    /// Ignored while the connection is already being made or connected.
    #[serde(rename = "connection.connect")]
    ConnectionConnect {
        /// The connection.
        connection_id: ConnectionId,
    },
    /// Sign out: stop a sign-in or a connection in progress, remove its
    /// tools and forget its tokens; the connection stays recorded.
    /// `connection.state` follows with `disconnected`.
    #[serde(rename = "connection.disconnect")]
    ConnectionDisconnect {
        /// The connection.
        connection_id: ConnectionId,
    },
    /// Sign out, then remove the connection's record; `connection.removed`
    /// follows.
    #[serde(rename = "connection.remove")]
    ConnectionRemove {
        /// The connection.
        connection_id: ConnectionId,
    },
    /// List the accounts the plugins of the team declare, with their state.
    #[serde(rename = "account.list")]
    AccountList,
    /// Sign in to a plugin's account: opens the service's page in the
    /// browser. Answered at once; `account.state` follows each step.
    #[serde(rename = "account.link")]
    AccountLink {
        /// The plugin that declares it.
        plugin_id: PluginId,
        /// The account.
        account_id: AccountId,
    },
    /// Sign out of a plugin's account and stop lending its token at once;
    /// `account.state` follows with `unlinked`.
    #[serde(rename = "account.unlink")]
    AccountUnlink {
        /// The plugin that declares it.
        plugin_id: PluginId,
        /// The account.
        account_id: AccountId,
    },
}
