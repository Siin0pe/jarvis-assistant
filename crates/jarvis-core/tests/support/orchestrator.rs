//! An orchestrator over the real agent loop, with the protocol's mock
//! voice and scripted model, and helpers to read its events. Shared by the
//! orchestrator's test files through `#[path]`, next to `fakes.rs`.

#![allow(
    dead_code,
    reason = "each test file uses a different part of the support"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use futures::stream::{self, BoxStream, StreamExt};
use jarvis_core::{
    AgentLoop, Clock, EventBus, Memory, Orchestrator, OrchestratorConfig, OrchestratorPorts,
    Profiles, SessionManager,
};
use jarvis_protocol::mock::{MockMemoryStore, MockSessionStore, MockSettingsStore, MockVoiceLink};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, CoreSettings, Engine, EngineError, EngineEvent, Event,
    EventEnvelope, Lang, ListenState, ModelProfile, ModelProfileId, PluginEngineSpec, PluginId,
    PluginNoticeMessage, TurnContext, TurnId, TurnStatus, UserInput, VoiceEvent, VoiceLink,
    WakeSource,
};
use tokio::sync::{broadcast, mpsc};
use tokio_util::sync::CancellationToken;

use crate::fakes::{self, Answer, FakeGate, FakeTools, MockChatModel};

#[path = "cards.rs"]
mod cards;
pub(crate) use cards::FakeCards;

/// An orchestrator and what a test looks at.
pub(crate) struct Setup<V = MockVoiceLink> {
    pub(crate) orchestrator: Arc<Orchestrator>,
    pub(crate) events: broadcast::Receiver<EventEnvelope>,
    pub(crate) voice: Arc<V>,
    pub(crate) model: Arc<MockChatModel>,
    pub(crate) tools: Arc<FakeTools>,
    pub(crate) profiles: Arc<FakeProfiles>,
    pub(crate) settings: Arc<MockSettingsStore>,
    pub(crate) history: Arc<MockSessionStore>,
    pub(crate) sessions: Arc<SessionManager>,
    /// What the memory kept, and the queries it recalled.
    pub(crate) memory: Arc<MockMemoryStore>,
    /// The memory service, to wait for its keeps.
    pub(crate) memory_service: Arc<Memory>,
}

/// The time of the tests' clock: 2026-12-04, 09:30 in Paris.
pub(crate) const NOW_MS: u64 = 1_796_373_000_000;

/// A clock stopped at [`NOW_MS`].
#[derive(Debug)]
pub(crate) struct FixedClock;

impl Clock for FixedClock {
    fn now_ms(&self) -> u64 {
        NOW_MS
    }
}

/// A clock at [`NOW_MS`] that the test moves by hand.
#[derive(Debug)]
pub(crate) struct ManualClock(AtomicU64);

impl ManualClock {
    pub(crate) fn new() -> Self {
        Self(AtomicU64::new(NOW_MS))
    }

    /// Moves the clock `ms` forward.
    pub(crate) fn advance(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Clock for ManualClock {
    fn now_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// French, no thinking, Paris time, on `freebsd`.
pub(crate) fn config(voice_output: bool) -> OrchestratorConfig {
    OrchestratorConfig {
        settings: CoreSettings {
            language: Lang::Fr,
            thinking: false,
            voice_output,
            ..CoreSettings::default()
        },
        time_zone: "Europe/Paris".into(),
        // A system no machine of the project runs: it can only come from here.
        os: "freebsd".into(),
    }
}

/// An orchestrator over the real loop, with the mock voice.
pub(crate) fn setup(answers: Vec<Answer>, tools: Arc<FakeTools>, voice_output: bool) -> Setup {
    setup_with(
        answers,
        tools,
        voice_output,
        Arc::new(MockVoiceLink::default()),
    )
}

/// The same, with the given voice.
pub(crate) fn setup_with<V: VoiceLink + 'static>(
    answers: Vec<Answer>,
    tools: Arc<FakeTools>,
    voice_output: bool,
    voice: Arc<V>,
) -> Setup<V> {
    let model = fakes::model(answers);
    let memory_store = Arc::new(MockMemoryStore::new());
    let memory = Arc::new(Memory::new(memory_store.clone()));
    let engine = AgentLoop::new(model.clone(), tools.clone(), FakeGate::allowing())
        .with_memory(Arc::clone(&memory));
    let profiles = Arc::new(FakeProfiles::new());
    let settings = Arc::new(MockSettingsStore::new(voice_output));
    let history = Arc::new(MockSessionStore::new());
    let sessions = Arc::new(SessionManager::new(history.clone()));
    let bus = EventBus::new();
    let events = bus.subscribe();
    let orchestrator = Arc::new(Orchestrator::new(
        OrchestratorPorts {
            engine: Arc::new(engine),
            voice: voice.clone(),
            profiles: profiles.clone(),
            cards: Arc::new(FakeCards::default()),
            settings: settings.clone(),
            sessions: sessions.clone(),
            memory: Arc::clone(&memory),
            clock: Arc::new(FixedClock),
        },
        bus,
        config(voice_output),
    ));
    Setup {
        orchestrator,
        events,
        voice,
        model,
        tools,
        profiles,
        settings,
        history,
        sessions,
        memory: memory_store,
        memory_service: memory,
    }
}

/// An orchestrator over `engine`, with the mock voice, voice off.
pub(crate) fn setup_engine(
    engine: Arc<dyn Engine>,
) -> (Arc<Orchestrator>, broadcast::Receiver<EventEnvelope>) {
    let (orchestrator, events, _voice) = setup_engine_with_voice(engine, false);
    (orchestrator, events)
}

/// An orchestrator over `engine`, with the mock voice, returned too.
pub(crate) fn setup_engine_with_voice(
    engine: Arc<dyn Engine>,
    voice_output: bool,
) -> (
    Arc<Orchestrator>,
    broadcast::Receiver<EventEnvelope>,
    Arc<MockVoiceLink>,
) {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let voice = Arc::new(MockVoiceLink::default());
    let orchestrator = setup_engine_on(engine, voice.clone(), bus, voice_output);
    (orchestrator, events, voice)
}

/// An orchestrator over `engine` and `voice`, publishing on `bus`.
pub(crate) fn setup_engine_on(
    engine: Arc<dyn Engine>,
    voice: Arc<MockVoiceLink>,
    bus: EventBus,
    voice_output: bool,
) -> Arc<Orchestrator> {
    let sessions = Arc::new(SessionManager::new(Arc::new(MockSessionStore::new())));
    setup_engine_recording(engine, voice, bus, voice_output, sessions)
}

/// An orchestrator over `engine` and `voice`, publishing on `bus` and
/// recording through `sessions`.
pub(crate) fn setup_engine_recording(
    engine: Arc<dyn Engine>,
    voice: Arc<MockVoiceLink>,
    bus: EventBus,
    voice_output: bool,
    sessions: Arc<SessionManager>,
) -> Arc<Orchestrator> {
    let cards = Arc::new(FakeCards::default());
    setup_engine_with_cards(engine, voice, bus, voice_output, sessions, cards)
}

/// An orchestrator over `engine` and `voice`, publishing on `bus`,
/// recording through `sessions`, its validation cards `cards`.
pub(crate) fn setup_engine_with_cards(
    engine: Arc<dyn Engine>,
    voice: Arc<MockVoiceLink>,
    bus: EventBus,
    voice_output: bool,
    sessions: Arc<SessionManager>,
    cards: Arc<FakeCards>,
) -> Arc<Orchestrator> {
    setup_engine_clocked(
        engine,
        voice,
        bus,
        voice_output,
        sessions,
        cards,
        Arc::new(FixedClock),
    )
}

/// An orchestrator over `engine` and `voice`, publishing on `bus`,
/// recording through `sessions`, its validation cards `cards`, on `clock`.
pub(crate) fn setup_engine_clocked(
    engine: Arc<dyn Engine>,
    voice: Arc<MockVoiceLink>,
    bus: EventBus,
    voice_output: bool,
    sessions: Arc<SessionManager>,
    cards: Arc<FakeCards>,
    clock: Arc<dyn Clock>,
) -> Arc<Orchestrator> {
    Arc::new(Orchestrator::new(
        OrchestratorPorts {
            engine,
            voice,
            profiles: Arc::new(FakeProfiles::new()),
            cards,
            settings: Arc::new(MockSettingsStore::new(voice_output)),
            sessions,
            memory: Arc::new(Memory::new(Arc::new(MockMemoryStore::new()))),
            clock,
        },
        bus,
        config(voice_output),
    ))
}

/// An engine the test drives: each turn streams what the test sends, and
/// ends with `Done { Interrupted }` as soon as it is cancelled (the
/// `Engine` contract).
#[derive(Default)]
pub(crate) struct DrivenEngine {
    turn: Mutex<Option<mpsc::UnboundedSender<EngineEvent>>>,
}

impl DrivenEngine {
    /// Sends `event` to the running turn.
    pub(crate) fn send(&self, event: EngineEvent) {
        let turn = self.turn.lock();
        turn.as_ref().expect("no turn").send(event).unwrap();
    }
}

#[async_trait]
impl Engine for DrivenEngine {
    fn run_turn(
        &self,
        _context: TurnContext,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        #[expect(
            clippy::disallowed_methods,
            reason = "a test fake: the test sends a few events of one turn"
        )]
        let (sender, receiver) = mpsc::unbounded_channel();
        *self.turn.lock() = Some(sender);
        stream::unfold(Some((receiver, cancel)), |state| async move {
            let (mut receiver, cancel) = state?;
            tokio::select! {
                biased;
                () = cancel.cancelled() => Some((done(TurnStatus::Interrupted), None)),
                event = receiver.recv() => {
                    let event = event?;
                    let last = matches!(event, EngineEvent::Done { .. });
                    Some((event, (!last).then_some((receiver, cancel))))
                }
            }
        })
        .boxed()
    }

    async fn register(&self, _plugin: PluginEngineSpec) -> Result<(), EngineError> {
        Ok(())
    }

    async fn unregister(&self, _plugin_id: &PluginId) {}

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

/// The engine's last event, with `status`.
pub(crate) fn done(status: TurnStatus) -> EngineEvent {
    EngineEvent::Done {
        status,
        error: None,
        usage: None,
    }
}

/// A typed request.
pub(crate) fn ask(text: &str) -> UserInput {
    UserInput::Text { text: text.into() }
}

/// A transcript of `text` said in `lang`, its speech ended at [`NOW_MS`].
pub(crate) fn said(text: &str, lang: Lang) -> VoiceEvent {
    VoiceEvent::Final {
        text: text.into(),
        lang,
        speech_end_ms: NOW_MS,
    }
}

/// Wakes Jarvis with the shortcut (`listen.wake`), as the wake word does,
/// and reads the `listen.state` and `listen.woke` it publishes: a spoken
/// request counts only once Jarvis listens (EF-25).
pub(crate) async fn wake(
    orchestrator: &Orchestrator,
    events: &mut broadcast::Receiver<EventEnvelope>,
) {
    assert_eq!(
        orchestrator.try_handle(Command::ListenWake).await,
        Ok(CommandOutcome::Accepted)
    );
    woke(events, WakeSource::Shortcut).await;
    assert_eq!(orchestrator.listen_state(), ListenState::Active);
}

/// Reads the events of a wake that opened or resumed the conversation:
/// `listen.state` ACTIVE, then `listen.woke` from `source` (JAR-183).
pub(crate) async fn woke(
    events: &mut broadcast::Receiver<EventEnvelope>,
    source: WakeSource,
) -> Vec<EventEnvelope> {
    let seen = vec![next(events).await, next(events).await];
    assert_eq!(
        seen[0].event,
        Event::ListenState {
            state: ListenState::Active
        }
    );
    assert_eq!(seen[1].event, Event::ListenWoke { source });
    seen
}

/// Says `text` in `lang` and waits for the turn it starts to end.
pub(crate) async fn spoken_turn(s: &mut Setup, text: &str, lang: Lang) -> TurnId {
    s.voice.emit(said(text, lang));
    let started = next(&mut s.events).await;
    assert_eq!(
        started.event,
        Event::TurnStarted {
            input: UserInput::Voice {
                text: text.into(),
                lang
            }
        }
    );
    let turn_id = started.turn_id.unwrap();
    until_ended(&mut s.events, &turn_id).await;
    turn_id
}

/// Waits until `done` holds, for 5 s at most.
pub(crate) async fn eventually(done: impl Fn() -> bool) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while !done() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("never happened");
}

/// The next event, within 5 s.
pub(crate) async fn next(events: &mut broadcast::Receiver<EventEnvelope>) -> EventEnvelope {
    tokio::time::timeout(Duration::from_secs(5), events.recv())
        .await
        .expect("no event")
        .expect("bus closed")
}

/// Events until the first that `wanted` accepts, included.
pub(crate) async fn until(
    events: &mut broadcast::Receiver<EventEnvelope>,
    wanted: impl Fn(&EventEnvelope) -> bool,
) -> Vec<EventEnvelope> {
    let mut seen = Vec::new();
    loop {
        let envelope = next(events).await;
        let found = wanted(&envelope);
        seen.push(envelope);
        if found {
            return seen;
        }
    }
}

/// Events until the `turn.ended` of `turn_id`, included.
pub(crate) async fn until_ended(
    events: &mut broadcast::Receiver<EventEnvelope>,
    turn_id: &TurnId,
) -> Vec<EventEnvelope> {
    until(events, |envelope| {
        matches!(envelope.event, Event::TurnEnded { .. })
            && envelope.turn_id.as_ref() == Some(turn_id)
    })
    .await
}

/// A short name for an event, to compare sequences.
pub(crate) fn kind(event: &Event) -> &'static str {
    match event {
        Event::TurnStarted { .. } => "started",
        Event::TurnDelta { .. } => "delta",
        Event::TurnWorking => "working",
        Event::ToolCall { .. } => "call",
        Event::ToolResult { .. } => "result",
        Event::UiShow { .. } => "ui",
        Event::TurnEnded { .. } => "ended",
        Event::SpeechState { .. } => "speech",
        _ => "other",
    }
}

/// Two profiles, `standard` active; `select` switches at once and records
/// what it was asked.
pub(crate) struct FakeProfiles {
    active: Mutex<ModelProfile>,
    selected: Mutex<Vec<ModelProfileId>>,
}

impl FakeProfiles {
    pub(crate) fn new() -> Self {
        Self {
            active: Mutex::new(fakes::profile()),
            selected: Mutex::default(),
        }
    }

    /// The light profile.
    pub(crate) fn light() -> ModelProfile {
        ModelProfile {
            name: ModelProfileId::new("light"),
            ..fakes::profile()
        }
    }

    /// The profiles `select` was asked for.
    pub(crate) fn selected(&self) -> Vec<ModelProfileId> {
        self.selected.lock().clone()
    }
}

#[async_trait]
impl Profiles for FakeProfiles {
    fn active(&self) -> ModelProfile {
        self.active.lock().clone()
    }

    fn all(&self) -> Vec<ModelProfile> {
        vec![fakes::profile(), Self::light()]
    }

    async fn add(&self, path: &str) -> Result<ModelProfile, CommandError> {
        Ok(ModelProfile::custom(path))
    }

    async fn select(&self, profile: &ModelProfileId) -> Result<(), CommandError> {
        self.selected.lock().push(profile.clone());
        let found = self.all().into_iter().find(|known| &known.name == profile);
        let found = found.ok_or_else(|| CommandError::UnknownProfile {
            profile: profile.clone(),
        })?;
        *self.active.lock() = found;
        Ok(())
    }
}
