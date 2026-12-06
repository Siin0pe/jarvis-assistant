//! The first word heard (ENF-01) end to end: a spoken request goes through
//! the orchestrator and the real agent loop to a scripted model, the
//! answer's first sentence reaches the voice, and its first sound
//! (`tts.started`) is measured from the end of speech `voice.final`
//! carries, on an injected clock, to the millisecond (JAR-112).
//!
//! Each step of the way takes its own time on that clock: the transcript
//! arrives, the model thinks before its first text, the voice synthesizes
//! the first sentence, the rest of the answer follows. A measure taken from
//! any other origin (the transcript's arrival, which is the turn's start, or
//! the sentence handed to the voice) or read at any other end (the turn's
//! end) gives another value.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;
use fakes::{FakeGate, FakeTools, finished, text};
use jarvis_core::{AgentLoop, Clock, EventBus, Orchestrator, OrchestratorPorts, SessionManager};
use jarvis_protocol::mock::{MockSessionStore, MockSettingsStore, MockVoiceLink};
use jarvis_protocol::{
    AnswerStream, ChatError, ChatEvent, ChatModel, ChatRequest, Event, EventEnvelope, FinishReason,
    Lang, LatencyStats, TurnId, UserInput, VoiceEvent,
};
use support::{
    FakeCards, FakeProfiles, NOW_MS, config, eventually, next, until, until_ended, wake,
};
use tokio::sync::{Notify, broadcast};

/// The recognizer's final text comes this long after the end of speech.
const TRANSCRIPT_MS: u64 = 400;
/// The model thinks this long before its first text.
const THINKING_MS: u64 = 300;
/// The voice's first sound comes this long after it got the first sentence.
const SYNTHESIS_MS: u64 = 250;
/// The rest of the answer, after the first sound.
const REST_MS: u64 = 1_000;
/// End of speech to first sound: the measure ENF-01 asks for.
const FIRST_WORD_MS: u32 = 950;

/// A clock the test moves by hand.
#[derive(Debug)]
struct ManualClock(AtomicU64);

impl ManualClock {
    fn advance(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Clock for ManualClock {
    fn now_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// A model that thinks for [`THINKING_MS`] on `clock`, streams `events`,
/// then waits for `release` before it finishes: the turn is still running
/// when the voice starts speaking.
struct HeldModel {
    events: Vec<ChatEvent>,
    release: Arc<Notify>,
    clock: Arc<ManualClock>,
}

struct HeldAnswer {
    events: VecDeque<ChatEvent>,
    release: Option<Arc<Notify>>,
    /// Moved forward by [`THINKING_MS`] before the first event, once.
    thinking: Option<Arc<ManualClock>>,
}

#[async_trait]
impl ChatModel for HeldModel {
    async fn chat(&self, _request: &ChatRequest) -> Result<Box<dyn AnswerStream>, ChatError> {
        Ok(Box::new(HeldAnswer {
            events: self.events.clone().into(),
            release: Some(self.release.clone()),
            thinking: Some(self.clock.clone()),
        }))
    }
}

#[async_trait]
impl AnswerStream for HeldAnswer {
    async fn next(&mut self) -> Result<Option<ChatEvent>, ChatError> {
        if let Some(clock) = self.thinking.take() {
            clock.advance(THINKING_MS);
        }
        // Holds before the last event (the end of the answer). The handle
        // is cleared only once the wait is over: a call dropped while it
        // waits holds again when called anew.
        if self.events.len() == 1
            && let Some(release) = &self.release
        {
            release.notified().await;
            self.release = None;
        }
        Ok(self.events.pop_front())
    }
}

struct Setup {
    orchestrator: Arc<Orchestrator>,
    events: broadcast::Receiver<EventEnvelope>,
    voice: Arc<MockVoiceLink>,
    history: Arc<MockSessionStore>,
    clock: Arc<ManualClock>,
    release: Arc<Notify>,
}

/// An orchestrator over the real loop and `model`'s answer, the mock
/// voice speaking, on a clock at [`NOW_MS`].
fn setup(answer: Vec<ChatEvent>) -> Setup {
    let release = Arc::new(Notify::new());
    let clock = Arc::new(ManualClock(AtomicU64::new(NOW_MS)));
    let model = Arc::new(HeldModel {
        events: answer,
        release: release.clone(),
        clock: clock.clone(),
    });
    let engine = AgentLoop::new(model, FakeTools::new(&[]), FakeGate::allowing());
    let voice = Arc::new(MockVoiceLink::default());
    let history = Arc::new(MockSessionStore::new());
    let bus = EventBus::new();
    let events = bus.subscribe();
    let orchestrator = Arc::new(Orchestrator::new(
        OrchestratorPorts {
            engine: Arc::new(engine),
            voice: voice.clone(),
            profiles: Arc::new(FakeProfiles::new()),
            cards: Arc::new(FakeCards::default()),
            settings: Arc::new(MockSettingsStore::new(true)),
            sessions: Arc::new(SessionManager::new(history.clone())),
            clock: clock.clone(),
        },
        bus,
        config(true),
    ));
    Setup {
        orchestrator,
        events,
        voice,
        history,
        clock,
        release,
    }
}

/// « Bonjour. », then the rest of the answer and its end.
fn answer() -> Vec<ChatEvent> {
    let mut events = text(&["Bonjour. ", "Il fait ", "beau."]);
    events.push(finished(FinishReason::Stop, Vec::new()));
    events
}

/// The user stops speaking, and the recognizer's final text arrives
/// [`TRANSCRIPT_MS`] later: returns the turn it starts.
async fn ask_aloud(s: &mut Setup) -> TurnId {
    wake(&s.orchestrator, &mut s.events).await;
    let speech_end_ms = s.clock.now_ms();
    s.clock.advance(TRANSCRIPT_MS);
    s.voice.emit(VoiceEvent::Final {
        text: "quel temps fait-il".into(),
        lang: Lang::Fr,
        speech_end_ms,
    });
    let started = next(&mut s.events).await;
    assert_eq!(
        started.event,
        Event::TurnStarted {
            input: UserInput::Voice {
                text: "quel temps fait-il".into(),
                lang: Lang::Fr,
            }
        }
    );
    started.turn_id.unwrap()
}

/// The voice gets the first sentence, synthesizes it for
/// [`SYNTHESIS_MS`], and its first sound comes out (`tts.started`).
async fn first_sound(s: &mut Setup, turn_id: &TurnId) {
    let voice = s.voice.clone();
    eventually(|| !voice.spoken().is_empty()).await;
    assert_eq!(
        s.voice.spoken()[0],
        (turn_id.clone(), "Bonjour.".to_owned(), Lang::Fr)
    );
    s.clock.advance(SYNTHESIS_MS);
    s.voice.emit(VoiceEvent::TtsStarted {
        turn_id: turn_id.clone(),
    });
    let speaking = until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::SpeechState { .. })
    })
    .await;
    assert_eq!(
        speaking.last().unwrap().event,
        Event::SpeechState { speaking: true }
    );
}

fn ended_latency(ended: &[EventEnvelope]) -> LatencyStats {
    let Event::TurnEnded { latency, .. } = &ended.last().unwrap().event else {
        panic!("{ended:?}");
    };
    *latency
}

/// The turn as the history store recorded it, once it holds `wanted`.
async fn recorded(s: &Setup, wanted: Option<u32>) -> LatencyStats {
    let session_id = s.orchestrator.session().id;
    let history = s.history.clone();
    let latency = move || {
        history
            .session(&session_id)
            .and_then(|session| session.turns.first().and_then(|turn| turn.latency))
    };
    let found = latency.clone();
    eventually(move || found().is_some_and(|latency| latency.first_word_ms == wanted)).await;
    latency().unwrap()
}

#[tokio::test]
async fn the_first_word_is_measured_from_the_end_of_speech_to_the_first_sound() {
    let mut s = setup(answer());
    let _listener = s.orchestrator.listen().unwrap();
    let turn_id = ask_aloud(&mut s).await;
    first_sound(&mut s, &turn_id).await;

    // The rest of the answer takes its time: the first word is not read at
    // the turn's end.
    s.clock.advance(REST_MS);
    s.release.notify_one();
    let ended = until_ended(&mut s.events, &turn_id).await;
    let latency = ended_latency(&ended);

    assert_eq!(latency.first_word_ms, Some(FIRST_WORD_MS), "{latency:?}");
    assert_eq!(recorded(&s, Some(FIRST_WORD_MS)).await, latency);
}

#[tokio::test]
async fn a_first_sound_after_the_turn_ended_is_measured_from_the_end_of_speech() {
    let mut s = setup(answer());
    let _listener = s.orchestrator.listen().unwrap();
    let turn_id = ask_aloud(&mut s).await;

    // The model answers at once; the voice has not spoken yet.
    s.release.notify_one();
    let ended = until_ended(&mut s.events, &turn_id).await;
    assert_eq!(ended_latency(&ended).first_word_ms, None);
    recorded(&s, None).await;

    first_sound(&mut s, &turn_id).await;

    let session = s.orchestrator.session();
    let latency = session.turns[0].latency.unwrap();
    assert_eq!(latency.first_word_ms, Some(FIRST_WORD_MS), "{latency:?}");
    assert_eq!(recorded(&s, Some(FIRST_WORD_MS)).await, latency);
}
