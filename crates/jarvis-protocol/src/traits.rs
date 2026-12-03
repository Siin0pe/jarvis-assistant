//! Interfaces between the core and the parts it drives (spec §5, principle 2).
//!
//! Implementations: `AgentLoop` (JAR-6), the voice chain (JAR-12 to JAR-16),
//! `LlamaServerManager` (JAR-5). Mocks live in [`crate::mock`].

use async_trait::async_trait;
use futures::stream::BoxStream;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

use crate::ids::{SessionId, TurnId};
use crate::model::{Endpoint, ModelHealth, ModelProfile};
use crate::permission::PermissionRequest;
use crate::tool::{ToolCall, ToolResult};
use crate::turn::{TurnStatus, UserInput};
use crate::voice::{VoiceEvent, VoiceMode};

/// What the engine needs to run a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnRequest {
    /// The turn.
    pub turn_id: TurnId,
    /// Its session, whose history the engine loads.
    pub session_id: SessionId,
    /// What the user asked.
    pub input: UserInput,
}

/// What an engine streams while it runs a turn.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineEvent {
    /// New answer text.
    TextDelta(String),
    /// The model calls a tool.
    ToolUse(ToolCall),
    /// The call waits for the user's confirmation.
    PermissionRequested(PermissionRequest),
    /// A tool returned.
    ToolResult(ToolResult),
    /// Last event of the stream.
    Done {
        /// How the turn ended.
        status: TurnStatus,
        /// What went wrong, when `status` is `Failed`.
        error: Option<String>,
    },
}

/// Runs turns: model calls, tool calls, guards (ADR-0003).
pub trait Engine: Send + Sync {
    /// Runs one turn and streams its progress.
    ///
    /// The stream always ends with [`EngineEvent::Done`]. When `cancel` fires,
    /// the engine stops the model request and running tools, then ends with
    /// `Done { status: Interrupted }`.
    fn run_turn(
        &self,
        request: TurnRequest,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent>;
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

/// The voice chain, as the core sees it.
#[async_trait]
pub trait VoiceLink: Send + Sync {
    /// Speaks one sentence of a turn's answer (`tts.speak`).
    async fn speak(&self, text: String, turn_id: TurnId) -> Result<(), VoiceError>;
    /// Stops speech within 100 ms (`tts.stop`).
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
    /// The server did not become healthy in time.
    #[error("model server not ready: {0}")]
    NotReady(String),
    /// The server could not be stopped cleanly.
    #[error("model server failed to stop: {0}")]
    Stop(String),
}

/// The local model server (`llama-server`, ADR-0002).
#[async_trait]
pub trait ModelServer: Send + Sync {
    /// Starts the server with a profile, or restarts it on another profile.
    /// Returns once it answers its health check.
    async fn start(&self, profile: &ModelProfile) -> Result<Endpoint, ModelError>;
    /// Stops the server.
    async fn stop(&self) -> Result<(), ModelError>;
    /// Current state.
    async fn health(&self) -> ModelHealth;
}
