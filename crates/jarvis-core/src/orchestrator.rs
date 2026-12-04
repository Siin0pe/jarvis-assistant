//! [`Orchestrator`]: conducts the turns (spec §6.2): creates them, runs the
//! engine, relays its events to the [`EventBus`], sends the answer to the
//! voice, and interrupts a turn on barge-in, « stop » or a new request.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use jarvis_protocol::{
    Engine, Event, ModelProfile, ModelServer, Session, TurnId, UserInput, VoiceLink,
};
use tokio::task::JoinHandle;
use tokio_util::sync::{CancellationToken, DropGuard};
use tracing::Instrument;

use crate::events::EventBus;

mod config;
mod speech;
mod state;
mod turn;

pub use config::OrchestratorConfig;
use state::Shared;

/// Conducts the turns of one session.
///
/// One turn runs at a time. A new request first interrupts the running turn:
/// its `turn.ended { interrupted }` is published before the new
/// `turn.started`, and its partial answer stays in the session for the next
/// turn. Interrupting cancels the engine (model request and tools) and stops
/// the voice; the engine ends within 200 ms (spec §6.2).
pub struct Orchestrator {
    engine: Arc<dyn Engine>,
    voice: Arc<dyn VoiceLink>,
    bus: EventBus,
    shared: Arc<Mutex<Shared>>,
    running: tokio::sync::Mutex<Option<Running>>,
}

impl std::fmt::Debug for Orchestrator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Orchestrator")
            .field("bus", &self.bus)
            .finish_non_exhaustive()
    }
}

/// The running turn. Dropped without [`Orchestrator::stop`] (the
/// orchestrator dropped, a panic), its guard still cancels the turn, which
/// then ends with `Done { Interrupted }`.
#[derive(Debug)]
struct Running {
    turn_id: TurnId,
    cancel: DropGuard,
    task: JoinHandle<()>,
}

impl Orchestrator {
    /// An orchestrator for a new session, publishing on `bus`.
    pub fn new(
        engine: Arc<dyn Engine>,
        voice: Arc<dyn VoiceLink>,
        bus: EventBus,
        config: OrchestratorConfig,
    ) -> Self {
        Self {
            engine,
            voice,
            bus,
            shared: Arc::new(Mutex::new(Shared::new(config))),
            running: tokio::sync::Mutex::new(None),
        }
    }

    /// Starts a turn for `input` (`turn.submit`, `voice.final`), after
    /// interrupting the running one. Returns at once with the turn's id;
    /// its events follow on the bus.
    pub async fn submit(&self, input: UserInput) -> TurnId {
        // Held only while one turn replaces another: the wait inside is the
        // end of an interrupted turn, which the engine bounds (200 ms).
        let mut running = self.running.lock().await;
        if let Some(previous) = running.take() {
            self.stop(previous).await;
        }
        let context = self.shared().begin(input);
        let turn_id = context.turn.id.clone();
        let lang = context.turn.lang;
        self.bus.publish(
            Some(turn_id.clone()),
            Event::TurnStarted {
                input: context.turn.input.clone(),
            },
        );

        let cancel = CancellationToken::new();
        let stream = self.engine.run_turn(context, cancel.clone());
        let relay = turn::Relay {
            bus: self.bus.clone(),
            voice: Arc::clone(&self.voice),
            shared: Arc::clone(&self.shared),
            turn_id: turn_id.clone(),
            lang,
            cancel: cancel.clone(),
            started: Instant::now(),
        };
        let span = tracing::info_span!("turn", turn_id = %turn_id.as_str());
        let task = tokio::spawn(relay.run(stream).instrument(span));
        *running = Some(Running {
            turn_id: turn_id.clone(),
            cancel: cancel.drop_guard(),
            task,
        });
        turn_id
    }

    /// Interrupts `turn_id` if it is the running turn (`turn.interrupt`,
    /// barge-in, « stop »), and returns once its `turn.ended` is published.
    /// A turn already over is accepted and nothing happens.
    pub async fn interrupt(&self, turn_id: &TurnId) {
        let mut running = self.running.lock().await;
        if let Some(current) = running.take_if(|current| &current.turn_id == turn_id) {
            self.stop(current).await;
        }
    }

    /// Silences the current answer without stopping the turn
    /// (`speech.stop`).
    pub async fn stop_speech(&self) {
        self.voice.stop().await;
    }

    /// Turns the spoken answers on or off (`voice.output`, EF-14).
    pub async fn set_voice_output(&self, enabled: bool) {
        self.shared().config.voice_output = enabled;
        self.bus.publish(None, Event::VoiceOutput { enabled });
        if !enabled {
            self.voice.stop().await;
        }
    }

    /// The model profile the next turns run on (EF-12, JAR-43).
    pub fn set_profile(&self, profile: ModelProfile) {
        let mut shared = self.shared();
        shared.session.profile = profile.name.clone();
        shared.config.profile = profile;
    }

    /// The session so far: its turns, the running one included.
    pub fn session(&self) -> Session {
        self.shared().session.clone()
    }

    /// Relays every state of `server` as `model.health` (ENF-05), the
    /// current one first, until the server is dropped.
    pub fn relay_model_health(&self, server: &dyn ModelServer) -> JoinHandle<()> {
        let mut updates = server.health_updates();
        let bus = self.bus.clone();
        tokio::spawn(async move {
            loop {
                let health = updates.borrow_and_update().clone();
                bus.publish(None, Event::ModelHealth { health });
                if updates.changed().await.is_err() {
                    return;
                }
            }
        })
    }

    /// Cancels a turn, stops the voice, and waits for the turn's end.
    ///
    /// The voice is stopped at once (speech stops within 100 ms, spec
    /// §6.1), and once more when the turn has ended: a sentence handed over
    /// just as the token was cancelled is cut too.
    async fn stop(&self, running: Running) {
        let Running {
            turn_id,
            cancel,
            task,
        } = running;
        cancel.disarm().cancel();
        self.voice.stop().await;
        if let Err(err) = task.await {
            tracing::warn!(turn_id = %turn_id.as_str(), error = %err, "turn task failed");
        }
        self.voice.stop().await;
    }

    fn shared(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
