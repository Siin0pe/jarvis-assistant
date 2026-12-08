//! Interfaces between the core and the parts it drives (spec §5, principle 2;
//! DCD §7).
//!
//! Implementations: `AgentLoop` (JAR-6), the voice chain (JAR-12 to JAR-16),
//! `LlamaServerManager` (JAR-5). Mocks live in [`crate::mock`].

use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;
use futures::stream::BoxStream;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

use crate::chat::{ChatError, ChatEvent, ChatRequest};
use crate::history::{HistoryPage, HistoryQuery, SessionHead};
use crate::ids::SessionId;
use crate::ids::{ModelProfileId, PluginId, ToolCallId, TurnId};
use crate::model::{ModelHealth, ModelProfile};
use crate::notice::{PluginNotice, PluginNoticeClear};
use crate::plugin::ToolPolicy;
use crate::settings::{AudioDevice, CoreSettings};
use crate::tool::{ToolCall, ToolResult};
use crate::turn::{Session, Turn, TurnStatus};
use crate::voice::{Lang, ListenState, VoiceEvent, VoiceInfo, VoiceLevels, VoiceMode};

/// Everything the engine needs to run one turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnContext {
    /// The session's previous turns, oldest first: the history the model
    /// reads. Shared, not copied: each turn hands over pointers to the turns
    /// the session already holds, so the cost of a turn does not grow with
    /// the conversation's text (JAR-9).
    pub history: Vec<Arc<Turn>>,
    /// The turn to run.
    pub turn: Turn,
    /// The active model profile (`baseUrl`, model, context size), EF-12.
    pub profile: ModelProfile,
    /// Context added to the system prompt by plugins subscribed to
    /// `turn.before`, and by the core for this turn only (« plus court »
    /// asks to shorten the last answer, JAR-114), read-only.
    pub extra_context: Vec<String>,
    /// Now, in milliseconds since the Unix epoch, and the IANA time zone:
    /// the model turns "demain à 9 h" into a date with them.
    pub now_ms: u64,
    /// The system's IANA time zone, for example `Europe/Paris`.
    pub time_zone: String,
    /// The system Jarvis runs on, as Rust names it (`windows`, `linux`,
    /// `macos`): the model suggests paths and commands for it.
    pub os: String,
    /// Thinking mode (`CoreSettings::thinking`).
    pub thinking: bool,
}

/// Defined with the chat types, which report it; the engine's events carry
/// it too. Imported from `chat`, never the other way: `chat` imports no
/// trait (AGENTS.md, « Split by dependency too »).
pub use crate::chat::TokenUsage;

/// What an engine streams while it runs a turn (spec §6.2, step 3).
///
/// Plans and cards do not go through this stream: the engine hands the
/// tool calls of one model response to the `PermissionGate` together, and
/// the gate publishes `tool.plan` and `permission.request` and waits for the
/// answer itself. Only the calls it allows are run and streamed.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineEvent {
    /// New answer text (`text_delta`).
    TextDelta(String),
    /// The generation speed of the answer being written, in tokens per
    /// second, for the telemetry only: it neither shows nor speaks anything.
    Speed(f32),
    /// A tool call starts, allowed by the gate (`tool_use`).
    ToolUse(ToolCall),
    /// A running tool reports progress (MCP progress notification).
    ToolProgress {
        /// The running call.
        call_id: ToolCallId,
        /// What it is doing.
        message: Option<String>,
        /// Work done.
        progress: Option<f64>,
        /// Total work, when known.
        total: Option<f64>,
    },
    /// A tool returned (`tool_result`).
    ToolResult(ToolResult),
    /// Last event of the stream (`done`).
    Done {
        /// How the turn ended.
        status: TurnStatus,
        /// What went wrong, when `status` is `Failed`.
        error: Option<String>,
        /// Token counts, when the model answered.
        usage: Option<TokenUsage>,
    },
}

/// One MCP server of a plugin, resolved by the plugin host from the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerSpec {
    /// Server name, from the manifest.
    pub name: String,
    /// Absolute path of the binary.
    pub command: String,
    /// Arguments.
    pub args: Vec<String>,
    /// Environment: the plugin's settings as `JARVIS_SETTING_<KEY>`, secrets
    /// included. Never logged.
    pub env: Vec<(String, String)>,
}

/// A skill a plugin ships: one Markdown file of its `skills/` folder. The
/// system prompt lists it by name with its first line; the model reads it
/// with the core tool `load_skill` (spec §6.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillDoc {
    /// Its name: the file name without `.md`.
    pub name: String,
    /// Its Markdown text.
    pub text: String,
}

/// What a plugin brings to the engine, registered when it is enabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginEngineSpec {
    /// The plugin.
    pub plugin_id: PluginId,
    /// Its MCP servers.
    pub servers: Vec<McpServerSpec>,
    /// Its skills, read from its `skills/` folder by the application: the
    /// core reads no file (ADR-0023).
    pub skills: Vec<SkillDoc>,
    /// Permission metadata of its sensitive tools.
    pub tools: Vec<ToolPolicy>,
}

/// What a plugin's MCP server sends outside a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginNoticeMessage {
    /// [`crate::notice::PLUGIN_NOTICE_METHOD`].
    Show(PluginNotice),
    /// [`crate::notice::PLUGIN_NOTICE_CLEAR_METHOD`].
    Clear(PluginNoticeClear),
}

/// Errors of an [`Engine`].
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// An MCP server could not be started or listed its tools wrongly.
    #[error("MCP server {name} of {plugin_id}: {reason}")]
    Mcp {
        /// The plugin.
        plugin_id: PluginId,
        /// The server.
        name: String,
        /// What went wrong.
        reason: String,
    },
    /// The plugin's skills folder could not be read.
    #[error("skills of {plugin_id}: {reason}")]
    Skills {
        /// The plugin.
        plugin_id: PluginId,
        /// What went wrong.
        reason: String,
    },
}

/// Runs turns: model calls, tool calls, guards (ADR-0003).
#[async_trait]
pub trait Engine: Send + Sync {
    /// Runs one turn and streams its progress.
    ///
    /// The stream always ends with [`EngineEvent::Done`]. When `cancel` fires
    /// (barge-in, "stop", a new request, the end of a pending card), the
    /// engine stops the model request and the running tools (MCP
    /// `notifications/cancelled`), then ends with `Done { status:
    /// Interrupted }` within 200 ms (spec §6.2); no other event follows a cancellation.
    /// The text streamed so far stays in `Turn::output`, so the next turn
    /// can build on it ("non, plutôt…").
    ///
    /// The caller calls it inside the turn's `tracing` span; the work the
    /// engine spawns stays in that span, so its log lines carry the turn's
    /// id (ENF-10).
    fn run_turn(
        &self,
        context: TurnContext,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent>;

    /// Adds a plugin's tools and skills (plugin enabled, EF-10). Replaces a
    /// previous registration of the same plugin.
    ///
    /// # Errors
    ///
    /// [`EngineError::Mcp`] when a server cannot start, [`EngineError::Skills`]
    /// when its skills cannot be read: the plugin is then not enabled at all.
    async fn register(&self, plugin: PluginEngineSpec) -> Result<(), EngineError>;

    /// Removes a plugin's tools and skills (plugin disabled, EF-10).
    async fn unregister(&self, plugin_id: &PluginId);

    /// Notices sent by plugins ([`crate::notice::PLUGIN_NOTICE_METHOD`]),
    /// outside any turn. Single consumer, the core, which drops those of
    /// plugins without the `notify` permission. Bounded: a plugin is another
    /// process and may send without end, so the host drops a notice past
    /// its queue and logs it rather than grow Jarvis's memory (ADR-0029).
    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>>;
}

/// Errors of a [`VoiceLink`].
#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    /// The audio device is missing or failed.
    #[error("audio device: {0}")]
    Device(String),
    /// Speech synthesis failed.
    #[error("speech synthesis: {0}")]
    Synthesis(String),
    /// The voice models cannot be read: the manifest, or a model's folder.
    #[error("voice models: {0}")]
    Models(String),
}

/// The voice chain, as the core sees it (spec §6.1). The core's
/// `ListenController` drives it.
#[async_trait]
pub trait VoiceLink: Send + Sync {
    /// Queues one sentence of a turn's answer (`tts.speak`), with the voice
    /// of its language.
    async fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), VoiceError>;
    /// No more sentences for `turn_id`: the core calls it once after a
    /// turn's last [`speak`](Self::speak). The voice then speaks a sentence
    /// it held back and sends `tts.ended` after the turn's last sound.
    async fn end_turn(&self, turn_id: TurnId);
    /// Stops speech within 100 ms and empties the queue (`tts.stop`).
    async fn stop(&self);
    /// Changes how the microphone is used (`voice.set_mode`).
    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError>;
    /// Moves the chain between wake-word only (`Idle`, `Paused`) and
    /// listening to a request (`Active`): shortcut, resume, end of conversation.
    async fn set_listen_state(&self, state: ListenState);
    /// Push-to-talk key pressed or released, in `Ptt` mode.
    async fn push_to_talk(&self, pressed: bool);
    /// Applies the voice settings: wake word sensitivity, microphone,
    /// voices. Called at start and on `settings.changed`.
    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError>;
    /// The microphones (`audio.devices`).
    async fn input_devices(&self) -> Vec<AudioDevice>;
    /// The voices of speech synthesis `models.lock` lists, in its order,
    /// each with whether its model is downloaded (`voice.list`).
    ///
    /// # Errors
    ///
    /// A [`VoiceError`] when the manifest or a model's folder cannot be
    /// read: never a voice shown as missing when it may be there.
    async fn voices(&self) -> Result<Vec<VoiceInfo>, VoiceError>;
    /// Starts or stops measuring sound levels (HUD visible or not).
    async fn report_levels(&self, enabled: bool);
    /// The latest sound levels, updated at most 30 times a second while
    /// reported; the core relays them as `voice.level`.
    fn levels(&self) -> watch::Receiver<VoiceLevels>;
    /// The voice events. Single consumer, the core: the first call returns
    /// the receiver, later calls `None`. Unbounded on purpose, an exception
    /// to bounding every queue (ADR-0029): the voice chain sends a few
    /// events per sentence and must never wait, or the microphone falls
    /// behind, and no `voice.final` or `voice.bargein` may be dropped.
    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>>;
}

/// Errors of a [`ModelServer`].
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    /// The server process could not start.
    #[error("model server failed to start: {0}")]
    Start(String),
    /// The server did not answer its health check in time.
    #[error("model server not ready: {0}")]
    NotReady(String),
    /// The server could not be stopped cleanly.
    #[error("model server failed to stop: {0}")]
    Stop(String),
}

/// The language model, one streamed answer per request (spec §6.2).
/// `jarvis-model` implements it for llama-server; the agent loop depends
/// only on this trait.
#[async_trait]
pub trait ChatModel: Send + Sync {
    /// Sends `request` and returns its streamed answer. Dropping the stream
    /// stops the request: that is how a turn is interrupted.
    ///
    /// # Errors
    ///
    /// A [`ChatError`] when the model is unavailable or refuses the request.
    async fn chat(&self, request: &ChatRequest) -> Result<Box<dyn AnswerStream>, ChatError>;
}

/// A streamed answer of the model.
#[async_trait]
pub trait AnswerStream: Send {
    /// The next event, `None` after [`ChatEvent::Finished`].
    ///
    /// # Errors
    ///
    /// A [`ChatError`] when the connection breaks or the answer is unreadable.
    async fn next(&mut self) -> Result<Option<ChatEvent>, ChatError>;
}

/// Where to send chat requests once the model server is ready.
///
/// It never leaves the core process, so it is not serialized. Its `Debug`
/// output hides the key: it must never reach a log.
#[derive(Clone, PartialEq, Eq)]
pub struct ModelEndpoint {
    /// OpenAI-compatible base URL, on 127.0.0.1, for example
    /// `http://127.0.0.1:8080`.
    pub base_url: String,
    /// Key to send as `Authorization: Bearer …`, `None` when the server
    /// asks for none.
    pub api_key: Option<String>,
}

impl fmt::Debug for ModelEndpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModelEndpoint")
            .field("base_url", &self.base_url)
            .field("api_key", &self.api_key.as_ref().map(|_| "<hidden>"))
            .finish()
    }
}

/// The local model server (`llama-server`, ADR-0002; spec §6.3).
#[async_trait]
pub trait ModelServer: Send + Sync {
    /// Starts the server for `profile`, or restarts it on another profile.
    /// Returns once `/health` answers.
    async fn start(&self, profile: &ModelProfile) -> Result<(), ModelError>;
    /// Stops the server.
    async fn stop(&self) -> Result<(), ModelError>;
    /// Current state.
    async fn health(&self) -> ModelHealth;
    /// Every change of state, latest value only. The core relays each change
    /// as `model.health`, including the ones the server makes by itself
    /// (crash, restart, giving up).
    fn health_updates(&self) -> watch::Receiver<ModelHealth>;
    /// Where to send chat requests, while the server is ready or degraded;
    /// `None` otherwise. The key changes at every launch.
    async fn endpoint(&self) -> Option<ModelEndpoint>;
}

/// Where the core's `ProfileManager` (JAR-43) records each profile switch
/// (`activeProfile` in `config.toml`, §6.6). Implemented by
/// `jarvis-storage`. The profiles themselves are read once at start, with
/// the rest of `config.toml`, and given to the `ProfileManager` as
/// [`SavedProfiles`](crate::SavedProfiles) (ADR-0022).
///
/// Small, blocking file I/O: an async caller runs it on a blocking thread.
pub trait ProfileStore: Send + Sync {
    /// Records `profile` as the active one, keeping the rest of the file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_active(&self, profile: &ModelProfileId) -> Result<(), StoreError>;
}

/// Where a change of the settings made by a command is recorded
/// (`voice.output`, `settings.update` and `theme.select` by the core's
/// orchestrator, the shortcuts' keys by the shell, in `config.toml`, §6.6),
/// so the next start
/// reads it back. Implemented by `jarvis-storage`. The settings themselves
/// are read once at start, with the rest of `config.toml` (ADR-0022).
///
/// Small, blocking file I/O: an async caller runs it on a blocking thread.
pub trait SettingsStore: Send + Sync {
    /// Records whether the answers are spoken (`voice.output`, EF-14),
    /// keeping the rest of the file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_voice_output(&self, enabled: bool) -> Result<(), StoreError>;

    /// Records the keys of the global shortcut `action` (`shortcut.set`,
    /// JAR-109), keeping the rest of the file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_shortcut(&self, action: crate::ShortcutAction, keys: &str) -> Result<(), StoreError>;

    /// Records the settings a `settings.update` changed (JAR-149): each key
    /// whose value differs from what the file holds, and nothing else,
    /// keeping the rest of the file. Neither `revision`, counted while
    /// Jarvis runs, nor `shortcuts`, recorded by
    /// [`save_shortcut`](Self::save_shortcut), is written.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_settings(&self, settings: &crate::CoreSettings) -> Result<(), StoreError>;

    /// Records the theme (`theme.select`, JAR-149), keeping the rest of the
    /// file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_theme(&self, theme: &crate::Theme) -> Result<(), StoreError>;
}

/// Where the core's `PermissionGate` (JAR-8) records the permission
/// settings (`permissions.toml`, §6.6) when they change: an "always allow"
/// answer or `permission.update`. Implemented by `jarvis-storage`; the
/// settings themselves are read once at start and given to the gate.
///
/// Small, blocking file I/O: an async caller runs it on a blocking thread.
pub trait PermissionStore: Send + Sync {
    /// Writes `settings`, replacing the file atomically.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save(&self, settings: &crate::PermissionSettings) -> Result<(), StoreError>;
}

/// Where the core's `PluginHost` (JAR-7) records which plugins the user
/// turned on or off (`plugin.enable`, `plugin.disable`), so the next start
/// keeps the choice. To be implemented by `jarvis-storage` in
/// `config.toml` (JAR-175).
///
/// Small, blocking file I/O: an async caller runs it on a blocking thread.
pub trait PluginStore: Send + Sync {
    /// Records whether `plugin_id` is on, keeping the rest of the file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_enabled(&self, plugin_id: &PluginId, enabled: bool) -> Result<(), StoreError>;
}

/// Where the core's `SessionManager` (JAR-9) keeps the conversations
/// (`jarvis.db`, ADR-0012), reads them back for `history.list`,
/// `history.get` and `history.resume`, and deletes them for
/// `history.delete` (EF-15). Implemented by `jarvis-storage`.
///
/// Blocking SQLite I/O: an async caller runs it on a blocking thread.
pub trait SessionStore: Send + Sync {
    /// Records `turn` of `session`: creates the session or updates its
    /// profile and last activity, then writes that one turn, replacing it
    /// when it was recorded before (a first word heard after its end). The
    /// other turns are not written again. A new turn goes after those of
    /// the session already recorded: turns are recorded in their order.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the database cannot be written.
    fn save_turn(&self, session: &SessionHead, turn: &Turn) -> Result<(), StoreError>;

    /// The session `id` with its turns, oldest first; `None` when it was
    /// never recorded.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the database cannot be read, or holds a
    /// value Jarvis cannot read.
    fn load_session(&self, id: &SessionId) -> Result<Option<Session>, StoreError>;

    /// One page of the recorded sessions matching `query`, most recent
    /// activity first.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the database cannot be read, or holds a
    /// value Jarvis cannot read.
    fn list_sessions(&self, query: &HistoryQuery<'_>) -> Result<HistoryPage, StoreError>;

    /// Deletes the session `id` and its turns; the memory items it taught
    /// lose their source and stay. `false` when it was never recorded.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the database cannot be written.
    fn delete_session(&self, id: &SessionId) -> Result<bool, StoreError>;
}

/// Errors of a [`ProfileStore`], a [`SettingsStore`], a [`PermissionStore`]
/// or a [`SessionStore`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// The change cannot be recorded.
    #[error("cannot record the change: {0}")]
    Write(String),
    /// What was recorded cannot be read.
    #[error("cannot read what was recorded: {0}")]
    Read(String),
}
