//! An orchestrator over the real agent loop, with the protocol's mock
//! voice and scripted model, and helpers to read its events. Shared by the
//! orchestrator's test files through `#[path]`, next to `fakes.rs`.

#![allow(
    dead_code,
    reason = "each test file uses a different part of the support"
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{AgentLoop, Clock, EventBus, Orchestrator, OrchestratorConfig, Profiles};
use jarvis_protocol::mock::{MockSettingsStore, MockVoiceLink};
use jarvis_protocol::{
    CommandError, Engine, Event, EventEnvelope, Lang, ModelProfile, ModelProfileId, TurnId,
    UserInput, VoiceLink,
};
use tokio::sync::mpsc;

use crate::fakes::{self, Answer, FakeGate, FakeTools, MockChatModel};

/// An orchestrator and what a test looks at.
pub(crate) struct Setup<V = MockVoiceLink> {
    pub(crate) orchestrator: Arc<Orchestrator>,
    pub(crate) events: mpsc::UnboundedReceiver<EventEnvelope>,
    pub(crate) voice: Arc<V>,
    pub(crate) model: Arc<MockChatModel>,
    pub(crate) tools: Arc<FakeTools>,
    pub(crate) profiles: Arc<FakeProfiles>,
    pub(crate) settings: Arc<MockSettingsStore>,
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

/// French, no thinking, Paris time, on `freebsd`.
pub(crate) fn config(voice_output: bool) -> OrchestratorConfig {
    OrchestratorConfig {
        language: Lang::Fr,
        thinking: false,
        time_zone: "Europe/Paris".into(),
        // A system no machine of the project runs: it can only come from here.
        os: "freebsd".into(),
        voice_output,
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
    let engine = AgentLoop::new(model.clone(), tools.clone(), FakeGate::allowing());
    let profiles = Arc::new(FakeProfiles::new());
    let settings = Arc::new(MockSettingsStore::new(voice_output));
    let bus = EventBus::new();
    let events = bus.subscribe();
    let orchestrator = Arc::new(Orchestrator::new(
        Arc::new(engine),
        voice.clone(),
        profiles.clone(),
        settings.clone(),
        Arc::new(FixedClock),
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
    }
}

/// An orchestrator over `engine`, with the mock voice, voice off.
pub(crate) fn setup_engine(
    engine: Arc<dyn Engine>,
) -> (Arc<Orchestrator>, mpsc::UnboundedReceiver<EventEnvelope>) {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let orchestrator = Orchestrator::new(
        engine,
        Arc::new(MockVoiceLink::default()),
        Arc::new(FakeProfiles::new()),
        Arc::new(MockSettingsStore::new(false)),
        Arc::new(FixedClock),
        bus,
        config(false),
    );
    (Arc::new(orchestrator), events)
}

/// An orchestrator over `engine`, with the mock voice, returned too.
pub(crate) fn setup_engine_with_voice(
    engine: Arc<dyn Engine>,
    voice_output: bool,
) -> (
    Arc<Orchestrator>,
    mpsc::UnboundedReceiver<EventEnvelope>,
    Arc<MockVoiceLink>,
) {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let voice = Arc::new(MockVoiceLink::default());
    let orchestrator = Orchestrator::new(
        engine,
        voice.clone(),
        Arc::new(FakeProfiles::new()),
        Arc::new(MockSettingsStore::new(voice_output)),
        Arc::new(FixedClock),
        bus,
        config(voice_output),
    );
    (Arc::new(orchestrator), events, voice)
}

/// A typed request.
pub(crate) fn ask(text: &str) -> UserInput {
    UserInput::Text { text: text.into() }
}

/// The next event, within 5 s.
pub(crate) async fn next(events: &mut mpsc::UnboundedReceiver<EventEnvelope>) -> EventEnvelope {
    tokio::time::timeout(Duration::from_secs(5), events.recv())
        .await
        .expect("no event")
        .expect("bus closed")
}

/// Events until the first that `wanted` accepts, included.
pub(crate) async fn until(
    events: &mut mpsc::UnboundedReceiver<EventEnvelope>,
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
    events: &mut mpsc::UnboundedReceiver<EventEnvelope>,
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
        self.selected.lock().unwrap().clone()
    }
}

#[async_trait]
impl Profiles for FakeProfiles {
    fn active(&self) -> ModelProfile {
        self.active.lock().unwrap().clone()
    }

    fn all(&self) -> Vec<ModelProfile> {
        vec![fakes::profile(), Self::light()]
    }

    async fn select(&self, profile: &ModelProfileId) -> Result<(), CommandError> {
        self.selected.lock().unwrap().push(profile.clone());
        let found = self.all().into_iter().find(|known| &known.name == profile);
        let found = found.ok_or_else(|| CommandError::UnknownProfile {
            profile: profile.clone(),
        })?;
        *self.active.lock().unwrap() = found;
        Ok(())
    }
}
