//! Mock implementations of the traits, behind the `mock` feature.
//!
//! They let the voice, HUD and plugin projects work before the real core.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use futures::stream::{self, BoxStream, StreamExt};
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

use crate::ids::TurnId;
use crate::model::{Endpoint, ModelHealth, ModelProfile};
use crate::traits::{
    Engine, EngineEvent, ModelError, ModelServer, TurnRequest, VoiceError, VoiceLink,
};
use crate::turn::TurnStatus;
use crate::voice::{VoiceEvent, VoiceMode};

/// Replays a script of events, one every `delay`, for every turn.
#[derive(Debug, Clone)]
pub struct MockEngine {
    script: Vec<EngineEvent>,
    delay: Duration,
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
        Self { script, delay }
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
}

impl Engine for MockEngine {
    fn run_turn(
        &self,
        _request: TurnRequest,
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
        self.spoken
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Number of `stop` calls.
    #[must_use]
    pub fn stops(&self) -> u32 {
        *self.stops.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Current microphone mode.
    #[must_use]
    pub fn mode(&self) -> VoiceMode {
        *self.mode.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl VoiceLink for MockVoiceLink {
    async fn speak(&self, text: String, turn_id: TurnId) -> Result<(), VoiceError> {
        self.spoken
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((turn_id, text));
        Ok(())
    }

    async fn stop(&self) {
        *self.stops.lock().unwrap_or_else(PoisonError::into_inner) += 1;
    }

    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        *self.mode.lock().unwrap_or_else(PoisonError::into_inner) = mode;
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
        *self.health.lock().unwrap_or_else(PoisonError::into_inner) = health;
    }

    /// Makes the next `start` calls fail with `reason`; `None` restores them.
    pub fn fail_start(&self, reason: Option<String>) {
        *self
            .fail_start
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = reason;
    }
}

#[async_trait]
impl ModelServer for MockModelServer {
    async fn start(&self, _profile: &ModelProfile) -> Result<Endpoint, ModelError> {
        let failure = self
            .fail_start
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(reason) = failure {
            self.set_health(ModelHealth::Down {
                reason: reason.clone(),
            });
            return Err(ModelError::Start(reason));
        }
        self.set_health(ModelHealth::Ready);
        Ok(Endpoint {
            base_url: "http://127.0.0.1:8080".to_owned(),
        })
    }

    async fn stop(&self) -> Result<(), ModelError> {
        self.set_health(ModelHealth::Stopped);
        Ok(())
    }

    async fn health(&self) -> ModelHealth {
        self.health
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
