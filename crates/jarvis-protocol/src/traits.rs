//! Interfaces between the core and the parts it drives (spec §5, principle 2;
//! DCD §7).
//!
//! Implementations: `AgentLoop`, the voice chain,
//! `LlamaServerManager`. Mocks live in [`crate::mock`].

use crate::units::Timestamp;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures::stream::BoxStream;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

use crate::chat::{ChatError, ChatEvent, ChatRequest};
use crate::embedding::Embedding;
use crate::gpu::GraphicsChoice;
use crate::home::PluginHomeLine;
use crate::ids::{PluginId, ToolCallId, TurnId};
use crate::model::{ModelHealth, ModelProfile};
use crate::notice::{PluginNotice, PluginNoticeClear};
use crate::plugin::ToolPolicy;
use crate::screen_reading::ScreenReading;
use crate::settings::{AudioDevice, CoreSettings};
use crate::tool::{ToolCall, ToolResult};
use crate::turn::{Turn, TurnStatus};
use crate::voice::{Lang, ListenState, VoiceEvent, VoiceInfo, VoiceLevels, VoiceMode};

mod stores;

pub use stores::{
    PermissionStore, PluginStore, ProfileStore, RecordedSettings, SecretValues, SessionStore,
    SettingsStore, StoreError,
};

/// Everything the engine needs to run one turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnContext {
    /// The session's previous turns, oldest first: the history the model
    /// reads. Shared, not copied: each turn hands over pointers to the turns
    /// the session already holds, so the cost of a turn does not grow with
    /// the conversation's text.
    pub history: Vec<Arc<Turn>>,
    /// The turn to run.
    pub turn: Turn,
    /// The active model profile (`baseUrl`, model, context size), EF-12.
    pub profile: ModelProfile,
    /// Context the core gives the model with this request only
    /// (the calls a card it closed asked for), read-only.
    /// Plugins receive no turn hook.
    pub extra_context: Vec<String>,
    /// Now, in milliseconds since the Unix epoch, and the IANA time zone:
    /// the model turns "demain à 9 h" into a date with them.
    pub now_ms: Timestamp,
    /// The system's IANA time zone, for example `Europe/Paris`.
    pub time_zone: String,
    /// The system Jarvis runs on, as Rust names it (`windows`, `linux`,
    /// `macos`): the model suggests paths and commands for it.
    pub os: String,
    /// Where the user's folders are: the model guessed them.
    pub folders: Arc<UserFolders>,
    /// Thinking mode (`CoreSettings::thinking`).
    pub thinking: bool,
    /// The tools close to the request are looked for
    /// (`CoreSettings::tool_search`).
    pub tool_search: bool,
    /// A plugin's tool the user ran (`tool.run`, from its window or a
    /// button): the turn runs this one call, reviewed by the gate like any
    /// other, and asks the model nothing.
    pub action: Option<RequestedAction>,
}

/// The user's own folders, as the system gives them: one may be moved to
/// another drive or named in the user's language. `None` for one the system
/// does not know.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserFolders {
    /// The user's own folder, which usually holds the others.
    pub home: Option<String>,
    /// What the desktop shows.
    pub desktop: Option<String>,
    /// Where programs save documents by default.
    pub documents: Option<String>,
    /// Where browsers save files by default.
    pub downloads: Option<String>,
}

/// A tool run by the user from a plugin's surface (`tool.run`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestedAction {
    /// The plugin whose surface ran it: the tool must be one of its own.
    pub plugin_id: PluginId,
    /// The tool.
    pub tool: String,
    /// Its arguments, a JSON object.
    pub arguments: serde_json::Value,
}

/// Defined with the chat types, which report it; the engine's events carry
/// it too. Imported from `chat`, never the other way: `chat` imports no
/// trait (docs/rules/code.md, "Split by dependency too").
pub use crate::chat::TokenUsage;

/// What an engine streams while it runs a turn (spec §6.2, step 3).
///
/// Plans and cards do not go through this stream: the engine hands the
/// tool calls of one model response to the `PermissionGate` together, and
/// the gate publishes `tool.plan` and `permission.request` and waits for the
/// answer itself. Only the calls it allows are run and streamed as
/// [`EngineEvent::ToolUse`]; a refused one is reported by
/// [`EngineEvent::ToolRefused`], so the turn keeps it without showing it as
/// started, and gets a refused [`EngineEvent::ToolResult`] with no duration.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineEvent {
    /// New answer text (`text_delta`).
    TextDelta(String),
    /// The generation speed of the answer being written, in tokens per
    /// second, for the telemetry only: it neither shows nor speaks anything.
    Speed(f32),
    /// A tool call starts, allowed by the gate (`tool_use`).
    ToolUse(ToolCall),
    /// An allowed call starts whose tool is slow (its manifest's `slow`):
    /// the sentence that says the wait, in the turn's language, said by
    /// the core, never the model (ADR-0239).
    ToolSlow {
        /// The slow call, so its [`EngineEvent::ToolResult`] closes its own
        /// wait notice even when adjacent reads run together.
        call_id: ToolCallId,
        /// The sentence that says the wait, in the turn's language.
        text: String,
    },
    /// An allowed call waits for the user outside Jarvis, a sign-in in the
    /// browser: the sentence that says so, in the turn's language, shown
    /// until the call's result (ADR-0238).
    ToolAwaitsUser(String),
    /// A tool call the gate refused: it never runs, so no
    /// `tool.call` goes out, but the turn keeps it, and the history and a
    /// snapshot show it as refused by its result.
    ToolRefused(ToolCall),
    /// A running tool reports progress (MCP progress notification), or the
    /// core the part under way of the long file it gave (ADR-0236).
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
    ToolResult {
        /// The result.
        result: ToolResult,
        /// How long the tool ran, measured around the call; `None` for a
        /// call that never ran.
        duration: Option<Duration>,
    },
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
    /// Where the server gets the short tokens of its linked accounts at each
    /// call, when the host lends some.
    pub accounts: Option<crate::connection::PluginTokens>,
    /// The plugin's servers prepare their cards and refusals.
    pub prepare_cards: bool,
    /// The tool the core reads the plugin's line under the clock from.
    pub home_read: Option<crate::HomeRead>,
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
    /// core reads no file (ADR-0235).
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
    /// [`crate::home::PLUGIN_HOME_LINE_METHOD`].
    Home(PluginHomeLine),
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

/// Runs turns: model calls, tool calls, guards (ADR-0236).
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

    /// Runs `action` at once, outside any turn, when the permission gate
    /// lets it run unseen: a running tool of that plugin that only reads, that
    /// the tool's permission and the user's rules neither announce nor ask. Its
    /// result is `None` for any other call, which then runs in a turn of
    /// its own, where the gate shows, asks or refuses it. The call is
    /// bounded like a turn's, and its result reaches no model. By default,
    /// no call runs unseen.
    async fn run_unseen(&self, _action: &RequestedAction, _lang: Lang) -> Option<ToolResult> {
        None
    }

    /// Notices sent by plugins ([`crate::notice::PLUGIN_NOTICE_METHOD`]),
    /// outside any turn. Single consumer, the core, which drops those of
    /// plugins without the `notify` permission. Bounded: a plugin is another
    /// process and may send without end, so the host drops a notice past
    /// its queue and logs it rather than grow Jarvis's memory (ADR-0241).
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
    /// Queues a sentence spoken only if `still_relevant` is not cancelled
    /// before playback begins: if the step it announces finishes first, the
    /// voice drops it without cutting speech already playing (ADR-0241).
    async fn speak_while(
        &self,
        text: String,
        turn_id: TurnId,
        lang: Lang,
        still_relevant: CancellationToken,
    ) -> Result<(), VoiceError> {
        if still_relevant.is_cancelled() {
            return Ok(());
        }
        self.speak(text, turn_id, lang).await
    }
    /// No more sentences for `turn_id`: the core calls it once after a
    /// turn's last [`speak`](Self::speak). The voice sends `tts.ended` after
    /// the turn's last sound, or `tts.silent` when the turn ended without
    /// making any sound, or had sounded before another turn did. A turn
    /// without a sound ends the one that sounds first, whose `tts.ended`
    /// comes ahead of the `tts.silent`; that turn may go on, and end again.
    async fn end_turn(&self, turn_id: TurnId);
    /// `turn_id` starts to run: a stop heard from now on, in an utterance
    /// begun after it, is for it ([`VoiceEvent::StopHeard`]).
    async fn turn_started(&self, _turn_id: TurnId) {}
    /// Stops speech within 100 ms and empties the queue (`tts.stop`).
    async fn stop(&self);
    /// Stops speech within 100 ms, empties the queue, and keeps `turn_id`
    /// silent until its [`end_turn`](Self::end_turn), even when its very
    /// first sentence has not reached the voice yet.
    async fn stop_turn(&self, turn_id: TurnId);
    /// The task of `turn_id`, silenced by [`stop_turn`](Self::stop_turn),
    /// sends nothing more. Another turn may be speaking, and its speech goes
    /// on: an [`end_turn`](Self::end_turn) would end it.
    async fn release_turn(&self, turn_id: TurnId) {
        self.end_turn(turn_id).await;
    }
    /// Changes how the microphone is used.
    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError>;
    /// Moves the chain between wake-word only (`Idle`, `Paused`) and
    /// listening to a request (`Active`): shortcut, resume, end of conversation.
    async fn set_listen_state(&self, state: ListenState);
    /// Push-to-talk key pressed or released, in `Ptt` mode; `press` is the
    /// number of the press. The chain answers each release with
    /// [`VoiceEvent::Released`] and its press, after the transcript of the
    /// utterance it ended.
    async fn push_to_talk(&self, pressed: bool, press: u32);
    /// Applies the voice settings: waking on the name, microphone,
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
    /// to bounding every queue (ADR-0241): the voice chain sends a few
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
    /// A `stop` or another `start` replaced this launch: not a failure.
    #[error("model server start cancelled")]
    Cancelled,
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

/// What a sentence heard while Jarvis thinks or speaks asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpokenIntent {
    /// Stop Jarvis now, without the model's own answer.
    Stop,
    /// Pause listening and stop the current turn.
    Pause,
    /// Nothing addressed to Jarvis: another voice, background speech or an
    /// empty remark.
    Nothing,
    /// A new request for the model.
    Request,
}

/// The short model request that judges a sentence heard while Jarvis thinks
/// or speaks. `jarvis-model` implements it for llama-server's spare slots.
#[async_trait]
pub trait SpeechJudge: Send + Sync {
    /// Judges `text`, said in `lang`, on the model named `model`. `None`
    /// when the model is not ready or its answer cannot be read: the caller
    /// leaves the running turn alone.
    async fn judge(&self, model: &str, text: &str, lang: Lang) -> Option<SpokenIntent>;
}

/// Reads what short texts mean, whatever their languages, so the core can
/// tell which are close.
#[async_trait]
pub trait TextEmbedder: Send + Sync {
    /// What each of `texts` means: as many as them, in their order. `None`
    /// when the model is not installed, not ready or too slow: the caller goes
    /// on without, as nothing depends on it. Cancel safe.
    async fn embed(&self, texts: &[String]) -> Option<Vec<Embedding>>;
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
/// It never leaves the core process, so it is not serialised. Its `Debug`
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

/// The settings each launch of the model server reads. A running server
/// keeps those it was launched with until it starts again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LaunchSettings {
    /// How finely it reads a screen capture (`--image-max-tokens`).
    pub screen_reading: ScreenReading,
    /// What it computes on (`--device`).
    pub graphics: GraphicsChoice,
}

impl From<&CoreSettings> for LaunchSettings {
    fn from(settings: &CoreSettings) -> Self {
        Self {
            screen_reading: settings.screen_reading,
            graphics: settings.graphics,
        }
    }
}

/// The local model server (`llama-server`, ADR-0242; spec §6.3).
#[async_trait]
pub trait ModelServer: Send + Sync {
    /// Starts the server for `profile`, or restarts it on another profile.
    /// Returns once `/health` answers.
    ///
    /// # Errors
    ///
    /// [`ModelError::Start`] or [`ModelError::NotReady`] when it does not come
    /// up, and [`ModelError::Stop`] when the server it replaces cannot be
    /// killed. [`ModelError::Cancelled`] when a `stop` or another `start`
    /// replaced this launch, never reported as a failure.
    async fn start(&self, profile: &ModelProfile) -> Result<(), ModelError>;
    /// Stops the server.
    ///
    /// # Errors
    ///
    /// [`ModelError::Stop`] when the process cannot be killed: it may still
    /// hold its port and its memory, and the health says `down`.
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
    /// The server at `silent` gave nothing to a request for too long: it is
    /// launched again, even if `/health` still answers. Its endpoint is gone
    /// when this returns, so the next request does not reach it. Nothing
    /// happens when `silent` is no longer the endpoint served.
    fn restart_silent(&self, silent: &ModelEndpoint);
    /// The settings of the next launches. A running server keeps its own
    /// until it starts again.
    fn launch_with(&self, settings: LaunchSettings);
    /// Whether the last launch read other settings than the last ones given:
    /// they came while its model loaded, and only another start reads them.
    /// `false` before any launch.
    fn launched_with_other_settings(&self) -> bool;
}
