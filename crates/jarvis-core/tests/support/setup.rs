//! An orchestrator over the real agent loop, with the protocol's mock voice
//! and scripted model: the setup builders, and what a test looks at.

use std::sync::Arc;

use jarvis_core::{
    AgentLoop, Clock, EventBus, Memory, Orchestrator, OrchestratorConfig, OrchestratorPorts,
    SessionManager,
};
use jarvis_protocol::mock::{
    MockMemoryStore, MockSessionStore, MockSettingsStore, MockSpeechJudge, MockVoiceLink,
};
use jarvis_protocol::{CoreSettings, Engine, EventEnvelope, Lang, VoiceLink};
use tokio::sync::broadcast;

use super::cards::FakeCards;
use super::clock::FixedClock;
use super::profiles::FakeProfiles;
use crate::support::fakes::{self, Answer, FakeGate, FakeTools, MockChatModel};

/// An orchestrator and what a test looks at.
pub(crate) struct Setup<V = MockVoiceLink> {
    pub(crate) orchestrator: Arc<Orchestrator>,
    pub(crate) bus: EventBus,
    pub(crate) events: broadcast::Receiver<EventEnvelope>,
    pub(crate) voice: Arc<V>,
    pub(crate) model: Arc<MockChatModel>,
    pub(crate) judge: Arc<MockSpeechJudge>,
    pub(crate) tools: Arc<FakeTools>,
    pub(crate) profiles: Arc<FakeProfiles>,
    pub(crate) settings: Arc<MockSettingsStore>,
    pub(crate) history: Arc<MockSessionStore>,
    pub(crate) sessions: Arc<SessionManager>,
    /// What the memory kept, and how many times it recalled.
    pub(crate) memory: Arc<MockMemoryStore>,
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
        folders: Arc::default(),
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
    setup_config(answers, tools, config(voice_output), voice)
}

/// The same, with the given configuration.
pub(crate) fn setup_config<V: VoiceLink + 'static>(
    answers: Vec<Answer>,
    tools: Arc<FakeTools>,
    config: OrchestratorConfig,
    voice: Arc<V>,
) -> Setup<V> {
    setup_config_clocked(answers, tools, config, voice, Arc::new(FixedClock))
}

/// The same, on `clock`.
pub(crate) fn setup_config_clocked<V: VoiceLink + 'static>(
    answers: Vec<Answer>,
    tools: Arc<FakeTools>,
    config: OrchestratorConfig,
    voice: Arc<V>,
    clock: Arc<dyn Clock>,
) -> Setup<V> {
    let model = fakes::model(answers);
    let judge = Arc::new(MockSpeechJudge::new(Vec::new()));
    let memory_store = Arc::new(MockMemoryStore::new());
    let memory = Arc::new(Memory::new(memory_store.clone()));
    let engine = AgentLoop::new(model.clone(), tools.clone(), FakeGate::allowing())
        .with_memory(Arc::clone(&memory));
    let profiles = Arc::new(FakeProfiles::new());
    let settings = Arc::new(MockSettingsStore::new(config.settings.voice_output));
    let history = Arc::new(MockSessionStore::new());
    let sessions = Arc::new(SessionManager::new(history.clone()));
    let bus = EventBus::new();
    let events = bus.subscribe();
    let orchestrator = Arc::new(Orchestrator::new(
        OrchestratorPorts {
            engine: Arc::new(engine),
            judge: judge.clone(),
            voice: voice.clone(),
            profiles: profiles.clone(),
            cards: Arc::new(FakeCards::default()),
            settings: settings.clone(),
            sessions: sessions.clone(),
            memory: Arc::clone(&memory),
            clock,
        },
        bus.clone(),
        config,
    ));
    Setup {
        orchestrator,
        bus,
        events,
        voice,
        model,
        judge,
        tools,
        profiles,
        settings,
        history,
        sessions,
        memory: memory_store,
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
    let ports = engine_ports(engine, voice, voice_output, sessions, cards, clock);
    Arc::new(Orchestrator::new(ports, bus, config(voice_output)))
}

/// [`setup_engine_on`], the sentences said while Jarvis is busy judged by
/// `judge`.
pub(crate) fn setup_engine_judged(
    engine: Arc<dyn Engine>,
    voice: Arc<MockVoiceLink>,
    bus: EventBus,
    voice_output: bool,
    judge: Arc<MockSpeechJudge>,
) -> Arc<Orchestrator> {
    let sessions = Arc::new(SessionManager::new(Arc::new(MockSessionStore::new())));
    let cards = Arc::new(FakeCards::default());
    let clock = Arc::new(FixedClock);
    let mut ports = engine_ports(engine, voice, voice_output, sessions, cards, clock);
    ports.judge = judge;
    Arc::new(Orchestrator::new(ports, bus, config(voice_output)))
}

fn engine_ports(
    engine: Arc<dyn Engine>,
    voice: Arc<MockVoiceLink>,
    voice_output: bool,
    sessions: Arc<SessionManager>,
    cards: Arc<FakeCards>,
    clock: Arc<dyn Clock>,
) -> OrchestratorPorts {
    OrchestratorPorts {
        engine,
        judge: Arc::new(MockSpeechJudge::new(Vec::new())),
        voice,
        profiles: Arc::new(FakeProfiles::new()),
        cards,
        settings: Arc::new(MockSettingsStore::new(voice_output)),
        sessions,
        memory: Arc::new(Memory::new(Arc::new(MockMemoryStore::new()))),
        clock,
    }
}
