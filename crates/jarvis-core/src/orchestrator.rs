//! [`Orchestrator`]: conducts the turns (spec §6.2): creates them, runs the
//! engine, relays its events to the [`EventBus`], sends the answer to the
//! voice, and interrupts a turn on barge-in, « stop » or a new request.

use std::sync::{Arc, OnceLock, Weak};
use std::time::Instant;

use jarvis_protocol::{
    CommandError, Engine, Event, Lang, ListenState, ModelHealth, ModelProfileId, ModelServer,
    NoticeLevel, RequestedAction, Session, SessionId, SettingsStore, SpeechJudge, TURN_SPAN,
    TurnContext, TurnId, UserInput, VoiceLink, VoiceMode,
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
mod card_answer;
mod commands;
mod config;
mod confirmation;
mod continuation;
mod direct;
mod first_launch;
mod interrupt;
mod judge;
mod markdown;
mod microphone;
mod pending_wait;
mod ports;
mod profile_switch;
mod running;
mod said;
mod sessions;
mod settings;
mod speech;
mod spoken;
mod spoken_question;
mod state;
mod theme;
mod tool_names;
mod turn;
mod turn_log;
mod turn_speech;
mod typed;
mod voice;
mod voice_output;
mod voice_replies;
mod voices;
mod wait;

use crate::messages;
pub use config::OrchestratorConfig;
pub use ports::{AddedProfile, BetweenAnswers, Cards, OrchestratorPorts, Profiles, SpokenAnswer};
use running::{Running, Slot};
pub(crate) use spoken_question::said_whole;
use state::Shared;
pub use state::TurnMeasures;

/// Conducts the turns of one session.
///
/// One turn runs at a time. A new request first interrupts the running turn:
/// the core closes the interrupted turn itself (`turn.ended { interrupted }`,
/// partial answer kept) before publishing the new `turn.started`, and lets the
/// old task drain in the background without holding the running lock
/// (ADR-0165). Interrupting cancels the engine (model request and tools),
/// closes open cards, and silences the voice for that turn within 200 ms
/// (spec §6.2).
///
/// Inputs: its methods, the HUD and CLI commands
/// ([`try_handle`](Self::try_handle)) and the voice's events
/// ([`listen`](Self::listen)). The listening states (IDLE, ACTIVE, PAUSED)
/// are its [`ListenController`]'s: a spoken request counts only while it
/// listens (EF-25).
pub struct Orchestrator {
    engine: Arc<dyn Engine>,
    judge: Arc<dyn SpeechJudge>,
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
    /// Interrupted turn tasks draining after the core closed their turn:
    /// profile switches, session changes, updates and shutdown wait for them
    /// (ADR-0165).
    draining: TaskTracker,
    /// Serializes callers waiting for `draining` to empty so one cannot reopen
    /// the tracker while another awaits it.
    drain_wait: tokio::sync::Mutex<()>,
    /// The last turn's hush token, cancelled by `speech.stop`: its wait is
    /// no longer said aloud. Read without waiting for `running`, which a
    /// turn being replaced holds.
    hush: Mutex<CancellationToken>,
    /// Held while a setting or the theme is recorded: one record at a
    /// time, each of the value in use.
    settings_write: Arc<tokio::sync::Mutex<()>>,
    /// The microphone's mode last published. Held by `voice.ptt` and
    /// `voice.mute` to their last voice call: a quick tap must not let
    /// the release overtake the press, nor a press reopen a microphone
    /// being cut.
    microphone: tokio::sync::Mutex<VoiceMode>,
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
            judge,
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
            judge,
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
            draining: TaskTracker::new(),
            drain_wait: tokio::sync::Mutex::default(),
            hush: Mutex::new(CancellationToken::new()),
            settings_write: Arc::default(),
            microphone: tokio::sync::Mutex::new(VoiceMode::Listen),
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
                    bus.notify(NoticeLevel::Error, model_down_text(lang), Delivery::Spoken);
                }
                if updates.changed().await.is_err() {
                    return;
                }
            }
        })
    }

    /// Starts a turn, after interrupting the running one. `spoken` is
    /// when a spoken request was said, for its first word (ENF-01) and the
    /// request it may go on with (ADR-0133).
    async fn start(
        &self,
        input: UserInput,
        spoken: Option<spoken::SpokenAt>,
    ) -> Result<TurnId, CommandError> {
        self.start_with(input, spoken, None, None).await
    }

    /// [`start`](Self::start), with `instruction` added to the system
    /// prompt of this turn only (« plus court »), or `action`, the one call
    /// the turn runs without the model (`tool.run`). Refused while an update
    /// is installed, before anything changes.
    async fn start_with(
        &self,
        input: UserInput,
        spoken: Option<spoken::SpokenAt>,
        instruction: Option<&'static str>,
        action: Option<RequestedAction>,
    ) -> Result<TurnId, CommandError> {
        // Serializes turn starts without waiting for the previous turn's task
        // to drain (ADR-0165).
        let mut running = self.running.lock().await;
        if running.installing() {
            return Err(CommandError::UpdateInstalling);
        }
        let mut card = None;
        if let Some(previous) = running.take_turn() {
            card = self.closing_card();
            self.stop(previous).await;
        } else if matches!(*running, Slot::Installing(_)) {
            // The turn before a failed install may still be sounding.
            self.voice.stop().await;
        }
        self.settle_calls(spoken.and_then(|spoken| spoken.start_ms))
            .await;
        let profile = self.profiles.active();
        let mut context = self
            .shared
            .lock()
            .begin_request(input, profile, spoken, card);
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
        Ok(self.launch(&mut running, context).await)
    }

    /// Runs the turn of `context`, the previous one ended, in `running`.
    async fn launch(&self, running: &mut Slot, context: TurnContext) -> TurnId {
        let turn_id = context.turn.id.clone();
        let started_at_ms = context.turn.started_at_ms;
        let lang = context.turn.lang;
        // A request is an exchange: the automatic pause waits for the
        // turn's end.
        self.listen.on_turn_started(turn_id.clone()).await;
        self.voice.turn_started(turn_id.clone()).await;
        self.bus.publish(
            Some(turn_id.clone()),
            Event::TurnStarted {
                input: context.turn.input.clone(),
                lang,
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
        let log = turn_log::TurnLog {
            bus: self.bus.clone(),
            shared: Arc::clone(&self.shared),
            turn_id: turn_id.clone(),
            started: Instant::now(),
            listen: Arc::clone(&self.listen),
        };
        let relay = turn::Relay {
            log: log.clone(),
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
            log,
            task,
        });
        turn_id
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
}

/// The notice that says the model server is down, in the answers' language.
// Also a first start that fails: nothing about earlier attempts.
fn model_down_text(lang: Lang) -> String {
    messages::model_down(lang)
}
