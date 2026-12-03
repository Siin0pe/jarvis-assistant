//! Mock implementations of the traits, behind the `mock` feature.
//!
//! They let the voice, HUD and plugin projects work before the real core.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use futures::stream::{self, BoxStream, StreamExt};
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

use crate::ids::{PluginId, TurnId};
use crate::model::{ModelHealth, ModelProfile};
use crate::traits::{
    Engine, EngineError, EngineEvent, McpServerSpec, ModelError, ModelServer, VoiceError, VoiceLink,
};
use crate::turn::{Session, Turn, TurnStatus};
use crate::voice::{VoiceEvent, VoiceMode};

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Replays a script of events, one every `delay`, for every turn, and records
/// the MCP servers registered.
#[derive(Debug)]
pub struct MockEngine {
    script: Vec<EngineEvent>,
    delay: Duration,
    servers: Mutex<Vec<McpServerSpec>>,
}

impl MockEngine {
    /// An engine that replays `script`. A final `Done { status: Done }` is
    /// added when the script does not end with `Done`.
    #[must_use]
    pub fn new(mut script: Vec<EngineEvent>, delay: Duration) -> Self {
        if !matches!(script.last(), Some(EngineEvent::Done { .. })) {
            script.push(EngineEvent::Done {
                status: TurnStatus::Done,
                error: None,
            });
        }
        Self {
            script,
            delay,
            servers: Mutex::default(),
        }
    }

    /// An engine that answers `text` word by word.
    #[must_use]
    pub fn answering(text: &str, delay: Duration) -> Self {
        let words = text
            .split_inclusive(' ')
            .map(|w| EngineEvent::TextDelta(w.to_owned()))
            .collect();
        Self::new(words, delay)
    }

    /// MCP servers currently registered.
    #[must_use]
    pub fn servers(&self) -> Vec<McpServerSpec> {
        lock(&self.servers).clone()
    }
}

#[async_trait]
impl Engine for MockEngine {
    fn run_turn(
        &self,
        _session: &Session,
        _turn: &Turn,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        let delay = self.delay;
        let events = self.script.clone().into_iter();
        stream::unfold(Some(events), move |state| {
            let cancel = cancel.clone();
            async move {
                let mut events = state?;
                tokio::select! {
                    () = cancel.cancelled() => {
                        Some((EngineEvent::Done { status: TurnStatus::Interrupted, error: None }, None))
                    }
                    () = tokio::time::sleep(delay) => {
                        let event = events.next()?;
                        let done = matches!(event, EngineEvent::Done { .. });
                        Some((event, if done { None } else { Some(events) }))
                    }
                }
            }
        })
        .boxed()
    }

    async fn register(&self, server: McpServerSpec) -> Result<(), EngineError> {
        lock(&self.servers).push(server);
        Ok(())
    }

    async fn unregister(&self, plugin_id: &PluginId) {
        lock(&self.servers).retain(|s| &s.plugin_id != plugin_id);
    }
}

/// Records what the core asks the voice chain, and emits events on demand.
#[derive(Debug)]
pub struct MockVoiceLink {
    spoken: Mutex<Vec<(TurnId, String)>>,
    stops: Mutex<u32>,
    mode: Mutex<VoiceMode>,
    events: broadcast::Sender<VoiceEvent>,
}

impl Default for MockVoiceLink {
    fn default() -> Self {
        Self {
            spoken: Mutex::default(),
            stops: Mutex::default(),
            mode: Mutex::new(VoiceMode::Listen),
            events: broadcast::channel(64).0,
        }
    }
}

impl MockVoiceLink {
    /// Sends an event to the subscribers, as the voice chain would.
    pub fn emit(&self, event: VoiceEvent) {
        // No subscriber is not an error for a mock.
        let _ = self.events.send(event);
    }

    /// Sentences spoken so far, with their turn.
    #[must_use]
    pub fn spoken(&self) -> Vec<(TurnId, String)> {
        lock(&self.spoken).clone()
    }

    /// Number of `stop` calls.
    #[must_use]
    pub fn stops(&self) -> u32 {
        *lock(&self.stops)
    }

    /// Current microphone mode.
    #[must_use]
    pub fn mode(&self) -> VoiceMode {
        *lock(&self.mode)
    }
}

#[async_trait]
impl VoiceLink for MockVoiceLink {
    async fn speak(&self, text: String, turn_id: TurnId) -> Result<(), VoiceError> {
        lock(&self.spoken).push((turn_id, text));
        Ok(())
    }

    async fn stop(&self) {
        *lock(&self.stops) += 1;
    }

    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        *lock(&self.mode) = mode;
        Ok(())
    }

    fn subscribe(&self) -> broadcast::Receiver<VoiceEvent> {
        self.events.subscribe()
    }
}

/// A model server whose behavior is set by the test.
#[derive(Debug)]
pub struct MockModelServer {
    health: Mutex<ModelHealth>,
    fail_start: Mutex<Option<String>>,
}

impl Default for MockModelServer {
    fn default() -> Self {
        Self {
            health: Mutex::new(ModelHealth::Stopped),
            fail_start: Mutex::default(),
        }
    }
}

impl MockModelServer {
    /// Forces the reported health (slow, degraded, down…).
    pub fn set_health(&self, health: ModelHealth) {
        *lock(&self.health) = health;
    }

    /// Makes the next `start` calls fail with `reason`; `None` restores them.
    pub fn fail_start(&self, reason: Option<String>) {
        *lock(&self.fail_start) = reason;
    }
}

#[async_trait]
impl ModelServer for MockModelServer {
    async fn start(&self, _profile: &ModelProfile) -> Result<(), ModelError> {
        let failure = lock(&self.fail_start).clone();
        if let Some(reason) = failure {
            self.set_health(ModelHealth::Down {
                reason: reason.clone(),
            });
            return Err(ModelError::Start(reason));
        }
        self.set_health(ModelHealth::Ready);
        Ok(())
    }

    async fn stop(&self) -> Result<(), ModelError> {
        self.set_health(ModelHealth::Stopped);
        Ok(())
    }

    async fn health(&self) -> ModelHealth {
        lock(&self.health).clone()
    }
}
