//! [`Orchestrator`]: conducts the turns (spec §6.2): creates them, runs the
//! engine, relays its events to the [`EventBus`], sends the answer to the
//! voice, and interrupts a turn on barge-in, « stop » or a new request.

use std::sync::{Arc, OnceLock, Weak};
use std::time::Instant;

use jarvis_protocol::{
    CommandError, Engine, Event, Lang, ListenState, ModelHealth, ModelProfileId, ModelServer,
    NoticeLevel, RequestedAction, Session, SessionId, SettingsStore, TURN_SPAN, TurnId, UserInput,
    VoiceLink,
};
use parking_lot::Mutex;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::events::{Delivery, EventBus};
use crate::listen::{ListenController, ListenTimeouts};
use crate::memory::Memory;
use crate::models_move::ModelsMoveGate;
use crate::plugins_tool::PluginLink;
use crate::sessions::SessionManager;
use crate::settings_tool::ShortcutKeys;

mod answer;
mod assistant_memory;
mod assistant_plugins;
mod assistant_settings;
mod between;
mod commands;
mod config;
mod confirmation;
mod direct;
mod first_launch;
mod pending_wait;
mod ports;
mod profile_switch;
mod running;
mod sessions;
mod settings;
mod speech;
mod state;
mod theme;
mod tool_names;
mod turn;
mod turn_log;
mod turn_speech;
mod voice;
mod voice_replies;
mod voices;
mod wait;

pub use config::OrchestratorConfig;
pub use ports::{Cards, OrchestratorPorts, Profiles, SpokenAnswer};
use running::{Running, Slot};
use state::Shared;
pub use state::TurnMeasures;

/// Conducts the turns of one session.
///
/// One turn runs at a time. A new request first interrupts the running turn:
/// its `turn.ended { interrupted }` is published before the new
/// `turn.started`, and its partial answer stays in the session for the next
/// turn. Interrupting cancels the engine (model request and tools) and stops
/// the voice; the engine ends within 200 ms (spec §6.2).
///
/// Inputs: its methods, the HUD and CLI commands
/// ([`try_handle`](Self::try_handle)) and the voice's events
/// ([`listen`](Self::listen)). The listening states (IDLE, ACTIVE, PAUSED)
/// are its [`ListenController`]'s: a spoken request counts only while it
/// listens (EF-25).
pub struct Orchestrator {
    engine: Arc<dyn Engine>,
    voice: Arc<dyn VoiceLink>,
    listen: Arc<ListenController>,
    profiles: Arc<dyn Profiles>,
    cards: Arc<dyn Cards>,
    settings: Arc<dyn SettingsStore>,
    sessions: Arc<SessionManager>,
    memory: Arc<Memory>,
    /// The plugin host, once `answer_plugins` gave it.
    plugins: PluginLink,
    bus: EventBus,
    shared: Arc<Mutex<Shared>>,
    running: tokio::sync::Mutex<Slot>,
    /// The last turn's hush token, cancelled by `speech.stop`: its wait is
    /// no longer said aloud. Read without waiting for `running`, which a
    /// turn being replaced holds.
    hush: Mutex<CancellationToken>,
    /// Held while a setting or the theme is recorded: one record at a
    /// time, each of the value in use.
    settings_write: Arc<tokio::sync::Mutex<()>>,
    /// Held by `voice.ptt` from a press or a release to its last voice
    /// call: a quick tap must not let the release overtake the press,
    /// which would leave the key held and the microphone in `Ptt`.
    ptt: tokio::sync::Mutex<()>,
    /// The records spoken commands started, waited for at the end.
    records: TaskTracker,
    /// The profile the model last asked to switch to once its answer ends,
    /// and the one task that applies it.
    pending_profile: Mutex<profile_switch::PendingSwitch>,
    /// The global shortcuts, which the shell owns, for `settings.set`.
    shortcut_keys: OnceLock<Weak<dyn ShortcutKeys>>,
    /// Held by `history.resume` and `history.delete` from their check to
    /// their change: a session deleted while it is resumed would be opened
    /// again, and its next turn would record it back. Turns never take it.
    history_change: tokio::sync::Mutex<()>,
    /// Held by a models folder move, set at assembly (ADR-0128).
    move_gate: OnceLock<Arc<ModelsMoveGate>>,
}

impl std::fmt::Debug for Orchestrator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Orchestrator")
            .field("bus", &self.bus)
            .finish_non_exhaustive()
    }
}

impl Orchestrator {
    /// An orchestrator for a new session, driving `ports` and publishing on
    /// `bus`.
    #[must_use]
    pub fn new(ports: OrchestratorPorts, bus: EventBus, config: OrchestratorConfig) -> Self {
        let OrchestratorPorts {
            engine,
            voice,
            profiles,
            cards,
            settings,
            sessions,
            memory,
            clock,
        } = ports;
        memory.set_enabled(config.settings.memory);
        let listen = ListenController::new(
            Arc::clone(&voice),
            bus.clone(),
            ListenTimeouts::from(&config.settings),
        );
        let shared = Shared::new(config, &profiles.active(), clock, Arc::clone(&sessions));
        Self {
            listen,
            engine,
            voice,
            profiles,
            cards,
            settings,
            sessions,
            memory,
            plugins: PluginLink::default(),
            bus,
            shared: Arc::new(Mutex::new(shared)),
            running: tokio::sync::Mutex::default(),
            hush: Mutex::new(CancellationToken::new()),
            settings_write: Arc::default(),
            ptt: tokio::sync::Mutex::new(()),
            records: TaskTracker::new(),
            pending_profile: Mutex::new(profile_switch::PendingSwitch::default()),
            shortcut_keys: OnceLock::new(),
            history_change: tokio::sync::Mutex::new(()),
            move_gate: OnceLock::new(),
        }
    }

    /// Starts a turn for `input` (`turn.submit`), after interrupting the
    /// running one. Returns at once with the turn's id; its events follow
    /// on the bus.
    ///
    /// # Errors
    ///
    /// [`CommandError::UpdateInstalling`] while an update is installed.
    pub async fn submit(&self, input: UserInput) -> Result<TurnId, CommandError> {
        self.start(input, None).await
    }

    /// Interrupts `turn_id` if it is the running turn (`turn.interrupt`),
    /// and returns once its `turn.ended` is published. A turn of this
    /// session already over is accepted and nothing happens.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownTurn`] when this session never had that turn.
    pub async fn interrupt(&self, turn_id: &TurnId) -> Result<(), CommandError> {
        let mut running = self.running.lock().await;
        if matches!(&*running, Slot::Turn(current) if &current.turn_id == turn_id)
            && let Some(current) = running.take_turn()
        {
            self.stop(current).await;
            return Ok(());
        }
        if self.shared.lock().knows(turn_id) {
            // An install's mark took the ended turn's place: the end of its
            // answer may still be playing.
            if matches!(*running, Slot::Installing(_)) {
                self.voice.stop().await;
            }
            Ok(())
        } else {
            Err(CommandError::UnknownTurn {
                turn_id: turn_id.clone(),
            })
        }
    }

    /// Silences the current answer without stopping the turn
    /// (`speech.stop`): the voice (§6.1, 100 ms), and the spoken wait
    /// announcement of the turn that was speaking, which stays unsaid.
    pub async fn stop_speech(&self) {
        let hush = self.hush.lock().clone();
        self.voice.stop().await;
        hush.cancel();
    }

    /// The listening state (`listen.state`).
    pub fn listen_state(&self) -> ListenState {
        self.listen.state()
    }

    /// Jarvis is not awake yet: the first-launch journey runs. The name
    /// heard is published as `listen.woke`, for the journey's microphone
    /// step, and opens no conversation until [`awaken`](Self::awaken).
    pub fn sleep(&self) {
        self.listen.sleep();
    }

    /// The journey ended: Jarvis listens to his name again.
    pub fn awaken(&self) {
        self.listen.awaken();
    }

    /// The conversation under way (`status`): `None` until its first turn,
    /// and again once `listen.stop` closed it.
    pub fn session_id(&self) -> Option<SessionId> {
        let shared = self.shared.lock();
        (!shared.session.is_empty()).then(|| shared.session.id().clone())
    }

    /// The turn running now, if any (`status`).
    pub fn active_turn(&self) -> Option<TurnId> {
        self.shared.lock().session.running().cloned()
    }

    /// The model server's last state (`status`): `stopped`, its first
    /// state, before any is relayed.
    pub fn model_health(&self) -> ModelHealth {
        self.shared
            .lock()
            .model
            .clone()
            .unwrap_or(ModelHealth::Stopped)
    }

    /// The model profile the next turn runs on (`status`).
    pub fn active_profile(&self) -> ModelProfileId {
        self.profiles.active().name
    }

    /// The last measures of the turns (`telemetry.tick`), the context as
    /// held by the active profile's model.
    pub fn measures(&self) -> TurnMeasures {
        let profile = self.profiles.active();
        self.shared.lock().measures(&profile)
    }

    /// The session so far: its turns, the running one included.
    pub fn session(&self) -> Session {
        // The turns are copied after the lock, not under it.
        let snapshot = self.shared.lock().session.snapshot();
        snapshot.into_session()
    }

    /// The session so far and the bus's last `seq`, read together: the
    /// text of its turns holds every `turn.delta` numbered up to that `seq`
    /// and none after it, as a delta is appended and published under the
    /// session's lock. The HUD's feed rebuilds a turn from it, then applies
    /// the deltas after the `seq` without showing one twice.
    pub fn session_at(&self) -> (Session, u64) {
        let (snapshot, seq) = {
            let shared = self.shared.lock();
            (shared.session.snapshot(), self.bus.last_seq())
        };
        // The turns are copied after the lock, not under it.
        (snapshot.into_session(), seq)
    }

    /// Relays every state of `server` as `model.health` (ENF-05), the
    /// current one first, until the server is dropped. A request made while
    /// the model is not ready is refused (`turn.submit`).
    ///
    /// A server that passes to [`ModelHealth::Down`] is announced once, by
    /// a notice said aloud like the other model notices (ADR-0013):
    /// it gave up, and a new `start` is the way back. Not during a profile
    /// switch, which goes back to the previous model and says so itself.
    pub fn relay_model_health(&self, server: &dyn ModelServer) -> JoinHandle<()> {
        let mut updates = server.health_updates();
        let bus = self.bus.clone();
        let profiles = Arc::clone(&self.profiles);
        let shared = Arc::clone(&self.shared);
        tokio::spawn(async move {
            loop {
                let health = updates.borrow_and_update().clone();
                let (was_down, lang) = {
                    let mut shared = shared.lock();
                    let previous = shared.model.replace(health.clone());
                    let lang = shared.config.settings.language;
                    (matches!(previous, Some(ModelHealth::Down { .. })), lang)
                };
                bus.publish(
                    None,
                    Event::ModelHealth {
                        health: health.clone(),
                    },
                );
                if !was_down && matches!(health, ModelHealth::Down { .. }) && !profiles.switching()
                {
                    bus.notify(
                        NoticeLevel::Error,
                        model_down_text(lang).to_owned(),
                        Delivery::Spoken,
                    );
                }
                if updates.changed().await.is_err() {
                    return;
                }
            }
        })
    }

    /// Starts a turn, after interrupting the running one. `speech_end_ms`
    /// is when a spoken request ended, for its first word (ENF-01).
    async fn start(
        &self,
        input: UserInput,
        speech_end_ms: Option<jarvis_protocol::Timestamp>,
    ) -> Result<TurnId, CommandError> {
        self.start_with(input, speech_end_ms, None, None).await
    }

    /// [`start`](Self::start), with `instruction` added to the system
    /// prompt of this turn only (« plus court »), or `action`, the one call
    /// the turn runs without the model (`tool.run`). Refused while an update
    /// is installed, before anything changes.
    async fn start_with(
        &self,
        input: UserInput,
        speech_end_ms: Option<jarvis_protocol::Timestamp>,
        instruction: Option<&'static str>,
        action: Option<RequestedAction>,
    ) -> Result<TurnId, CommandError> {
        // Held while one turn replaces another: the wait inside is the end
        // of an interrupted turn, which the engine bounds (200 ms, ADR-0016).
        let mut running = self.running.lock().await;
        if running.installing() {
            return Err(CommandError::UpdateInstalling);
        }
        if let Some(previous) = running.take_turn() {
            self.stop(previous).await;
        } else if matches!(*running, Slot::Installing(_)) {
            // The turn before a failed install may still be sounding.
            self.voice.stop().await;
        }
        let profile = self.profiles.active();
        let mut context = self.shared.lock().begin(input, profile, speech_end_ms);
        // Read in the history this turn gets: a session closed meanwhile
        // leaves no answer to shorten.
        let answered = context
            .history
            .iter()
            .any(|turn| !turn.output.trim().is_empty());
        context
            .extra_context
            .extend(instruction.filter(|_| answered).map(str::to_owned));
        context.action = action;
        let turn_id = context.turn.id.clone();
        let started_at_ms = context.turn.started_at_ms;
        let lang = context.turn.lang;
        // A request is an exchange: the automatic pause waits for the
        // turn's end.
        self.listen.on_turn_started().await;
        self.bus.publish(
            Some(turn_id.clone()),
            Event::TurnStarted {
                input: context.turn.input.clone(),
            },
        );

        let cancel = CancellationToken::new();
        let hush = CancellationToken::new();
        *self.hush.lock() = hush.clone();
        let started = tokio::time::Instant::now();
        // Before the engine starts: the relay says each plan the gate
        // announces (a step's « Je vais … »), whatever the turn's length.
        let seen = self.bus.subscribe();
        // Every log line of the turn carries its id (ENF-10): the engine
        // starts its work inside the span, the relay runs in it. At the
        // `ERROR` level, so that a level filter (`RUST_LOG=warn`) keeps it;
        // the application's logger keeps it under any filter.
        let span = tracing::error_span!(TURN_SPAN, turn_id = %turn_id.as_str());
        let stream = span.in_scope(|| self.engine.run_turn(context, cancel.clone()));
        let relay = turn::Relay {
            log: turn_log::TurnLog {
                bus: self.bus.clone(),
                shared: Arc::clone(&self.shared),
                turn_id: turn_id.clone(),
                started: Instant::now(),
                listen: Arc::clone(&self.listen),
            },
            voice: Arc::clone(&self.voice),
            lang,
            cancel: cancel.clone(),
            hush,
            started,
            tools: self.plugins.spoken_tools(),
        };
        let task = relay.spawn(stream, seen, span);
        *running = Slot::Turn(Running {
            turn_id: turn_id.clone(),
            started_at_ms,
            cancel: cancel.drop_guard(),
            task,
        });
        Ok(turn_id)
    }

    /// The id of the turn that runs, `None` once it ended: an ended turn
    /// stays in `running` until the next one, or an install, replaces it.
    async fn running_turn(&self) -> Option<TurnId> {
        self.running
            .lock()
            .await
            .live_turn()
            .map(|current| current.turn_id.clone())
    }

    /// Interrupts whatever turn runs (barge-in, « stop », a profile
    /// switch). With no turn running, still stops the voice: the end of an
    /// answer may still be playing.
    async fn interrupt_current(&self) {
        drop(self.interrupt_held().await);
    }

    /// « stop », its speech ended at `said_at_ms`: interrupts the turn said
    /// over, as [`interrupt_current`](Self::interrupt_current)
    /// does. A turn that started after it answers a later request, typed or
    /// said, and goes on: its transcript can come once that turn runs (the
    /// end of the utterance, a short word read again).
    async fn interrupt_said(&self, said_at_ms: jarvis_protocol::Timestamp) {
        let mut running = self.running.lock().await;
        if matches!(&*running, Slot::Turn(current) if current.started_at_ms > said_at_ms) {
            tracing::debug!("stop said ahead of the running turn, the turn goes on");
            return;
        }
        self.end_turn_in(&mut running).await;
    }

    /// Interrupts whatever turn runs, as [`interrupt_current`](Self::interrupt_current)
    /// does, and keeps the running lock: no turn starts until the caller,
    /// which changes the session, drops it.
    async fn interrupt_held(&self) -> tokio::sync::MutexGuard<'_, Slot> {
        let mut running = self.running.lock().await;
        self.end_turn_in(&mut running).await;
        running
    }

    /// Ends the turn in `slot`, or stops the voice when it holds none.
    async fn end_turn_in(&self, slot: &mut Slot) {
        match slot.take_turn() {
            Some(current) => self.stop(current).await,
            None => self.voice.stop().await,
        }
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
            ..
        } = running;
        cancel.disarm().cancel();
        self.voice.stop().await;
        if let Err(err) = task.await {
            tracing::warn!(turn_id = %turn_id.as_str(), error = %err, "turn task failed");
        }
        self.voice.stop().await;
    }
}

/// The notice that says the model server is down, in the answers' language.
fn model_down_text(lang: Lang) -> &'static str {
    match lang {
        // Also a first start that fails: nothing about earlier attempts.
        Lang::Fr => "Le modèle est arrêté. Relance-le dans les réglages.",
        Lang::En => "The model is down. Restart it in the settings.",
    }
}
