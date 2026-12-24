//! Helpers of the session tests: commands, spoken and typed turns,
//! and an orchestrator over a given engine with its history store. Shared by
//! `sessions.rs` and `history.rs` through `#[path]`, next to
//! `orchestrator.rs`.

#![allow(
    dead_code,
    reason = "each test file uses a different part of the support"
)]

use std::sync::Arc;

use jarvis_core::{EventBus, Orchestrator, SessionManager};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink};
use jarvis_protocol::{
    Command, CommandOutcome, Engine, Event, Lang, ListenState, TurnId, VoiceEvent,
};

use crate::support::{self, NOW_MS, ask, until, until_ended};

pub(crate) async fn handle(orchestrator: &Orchestrator, command: Command) -> CommandOutcome {
    orchestrator.try_handle(command).await.unwrap()
}

/// Says `text`, its speech ended one second before the clock's time, and
/// waits for the turn's end: its first word is heard exactly 1,000 ms after.
/// Says « Jarvis » first when Jarvis is not listening: a transcript counts
/// only then (EF-25).
pub(crate) async fn spoken(s: &mut support::Setup, text: &str) -> TurnId {
    if s.orchestrator.listen_state() != ListenState::Active {
        s.voice.emit(VoiceEvent::Wake);
    }
    s.voice.emit(VoiceEvent::Final {
        text: text.into(),
        lang: Lang::Fr,
        speech_start_ms: jarvis_protocol::Timestamp::new(NOW_MS - 1_000),
        speech_end_ms: jarvis_protocol::Timestamp::new(NOW_MS - 1_000),
    });
    let started = until(&mut s.events, |e| {
        matches!(e.event, Event::TurnStarted { .. })
    })
    .await;
    let turn_id = started.last().unwrap().turn_id.clone().unwrap();
    until_ended(&mut s.events, &turn_id).await;
    turn_id
}

/// Asks `text` and waits for the turn's end.
pub(crate) async fn turn(s: &mut support::Setup, text: &str) -> TurnId {
    let turn_id = s.orchestrator.submit(ask(text)).await.unwrap();
    until_ended(&mut s.events, &turn_id).await;
    turn_id
}

/// An orchestrator over `engine`, voice off, with its history store.
pub(crate) fn with_engine(
    engine: Arc<dyn Engine>,
) -> (
    Arc<Orchestrator>,
    tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>,
    Arc<MockSessionStore>,
    Arc<SessionManager>,
) {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let history = Arc::new(MockSessionStore::new());
    let sessions = Arc::new(SessionManager::new(history.clone()));
    let voice = Arc::new(MockVoiceLink::default());
    let orchestrator = support::setup_engine_recording(engine, voice, bus, false, sessions.clone());
    (orchestrator, events, history, sessions)
}
