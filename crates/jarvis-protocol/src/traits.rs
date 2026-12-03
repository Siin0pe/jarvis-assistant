//! Interfaces between the core and the parts it drives (spec §5, principle 2;
//! DCD §7).
//!
//! Implementations: `AgentLoop` (JAR-6), the voice chain (JAR-12 to JAR-16),
//! `LlamaServerManager` (JAR-5). Mocks live in [`crate::mock`].

use async_trait::async_trait;
use futures::stream::BoxStream;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

use crate::ids::{PluginId, TurnId};
use crate::model::{ModelHealth, ModelProfile};
use crate::tool::{ToolCall, ToolResult};
use crate::turn::{Session, Turn, TurnStatus};
use crate::voice::{VoiceEvent, VoiceMode};

/// What an engine streams while it runs a turn (spec §6.2, step 3).
///
/// Confirmation cards do not go through this stream: the `PermissionGate`
/// injected into the engine sends them to the HUD itself.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineEvent {
    /// New answer text (`text_delta`).
    TextDelta(String),
    /// The model calls a tool (`tool_use`).
    ToolUse(ToolCall),
    /// A tool returned (`tool_result`).
    ToolResult(ToolResult),
    /// Last event of the stream (`done`).
    Done {
        /// How the turn ended.
        status: TurnStatus,
        /// What went wrong, when `status` is `Failed`.
        error: Option<String>,
    },
}

/// An MCP server to connect, resolved by the plugin host from a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerSpec {
    /// The plugin it belongs to.
    pub plugin_id: PluginId,
    /// Server name, from the manifest.
    pub name: String,
    /// Absolute path of the binary.
    pub command: String,
    /// Arguments.
    pub args: Vec<String>,
}

/// Errors of an [`Engine`].
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// The MCP server could not be started or listed its tools wrongly.
    #[error("MCP server {name} of {plugin_id}: {reason}")]
    Mcp {
        /// The plugin.
        plugin_id: PluginId,
        /// The server.
        name: String,
        /// What went wrong.
        reason: String,
    },
}

/// Runs turns: model calls, tool calls, guards (ADR-0003).
#[async_trait]
pub trait Engine: Send + Sync {
    /// Runs one turn of `session` and streams its progress.
    ///
    /// The stream always ends with [`EngineEvent::Done`]. When `cancel` fires
    /// (barge-in, "stop"), the engine stops the model request and the running
    /// tools, then ends with `Done { status: Interrupted }`.
    fn run_turn(
        &self,
        session: &Session,
        turn: &Turn,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent>;

    /// Adds the tools of an MCP server (plugin enabled, EF-10).
    async fn register(&self, server: McpServerSpec) -> Result<(), EngineError>;

    /// Removes the tools of a plugin (plugin disabled, EF-10).
    async fn unregister(&self, plugin_id: &PluginId);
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
}

/// The voice chain, as the core sees it (spec §6.1).
#[async_trait]
pub trait VoiceLink: Send + Sync {
    /// Queues one sentence of a turn's answer (`tts.speak`).
    async fn speak(&self, text: String, turn_id: TurnId) -> Result<(), VoiceError>;
    /// Stops speech within 100 ms and empties the queue (`tts.stop`).
    async fn stop(&self);
    /// Changes how the microphone is used (`voice.set_mode`).
    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError>;
    /// Voice events, from now on.
    fn subscribe(&self) -> broadcast::Receiver<VoiceEvent>;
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
}
