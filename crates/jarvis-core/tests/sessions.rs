//! Sessions (EF-26, EF-27): each turn recorded once it ends, one
//! turn per write and in order, off the turn's way; a pause keeps the
//! conversation and a stop closes it; the engine given the past turns
//! without copying them. The history read back: `history.rs`.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use fakes::{FakeTools, says};
use futures::stream::{self, BoxStream, StreamExt};
use jarvis_core::{EventBus, SessionManager};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink};
use jarvis_protocol::{
    Command, CommandOutcome, Engine, EngineError, EngineEvent, Event, ListenState,
    PluginEngineSpec, PluginId, PluginNoticeMessage, Session, Turn, TurnContext, TurnId,
    TurnStatus, VoiceEvent,
};
use parking_lot::Mutex;
use sessions::{handle, spoken, turn, with_engine};
use support::{DrivenEngine, FakeCards, ManualClock, NOW_MS, ask, done, setup, until, until_ended};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

#[tokio::test]
async fn each_turn_is_recorded_once_when_it_ends() {
    let mut s = setup(
        vec![says(&["Il fait beau."]), says(&["Demain aussi."])],
        FakeTools::new(&[]),
        false,
    );
    let first = turn(&mut s, "météo ?").await;
    let second = turn(&mut s, "et demain ?").await;
    s.sessions.flush().await;

    // One write per turn, in order: never the whole session again.
    assert_eq!(s.history.saves(), [first, second]);
    let open = s.orchestrator.session();
    assert_eq!(s.history.session(&open.id), Some(open));
}

#[tokio::test]
async fn a_slow_disk_delays_no_turn_and_keeps_the_order() {
    let mut s = setup(
        vec![says(&["un"]), says(&["deux"])],
        FakeTools::new(&[]),
        false,
    );
    let release = s.history.hold_next_save();
    let first = turn(&mut s, "a").await;
    // The first record is held: the next turn still runs to its end.
    let second = tokio::time::timeout(Duration::from_secs(5), turn(&mut s, "b"))
        .await
        .expect("a held record delayed the next turn");
    assert_eq!(s.history.saves(), Vec::<TurnId>::new());

    release.send(()).unwrap();
    s.sessions.flush().await;
    assert_eq!(s.history.saves(), [first, second]);
}

#[tokio::test]
async fn a_turn_waiting_to_be_recorded_is_recorded_once_in_its_latest_version() {
    let mut s = setup(
        vec![says(&["un"]), says(&["Deux."])],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    let release = s.history.hold_next_save();
    let first = turn(&mut s, "a").await;
    let second = spoken(&mut s, "b").await;
    // Its first word is heard after its end, while its record waits.
    s.voice.emit(VoiceEvent::TtsStarted {
        turn_id: second.clone(),
    });
    until(&mut s.events, |e| {
        matches!(e.event, Event::SpeechState { speaking: true })
    })
    .await;

    release.send(()).unwrap();
    s.sessions.flush().await;
    assert_eq!(s.history.saves(), [first, second.clone()]);
    let recorded = s.history.session(&s.orchestrator.session().id).unwrap();
    let latency = recorded.turns[1].latency.unwrap();
    assert_eq!(
        latency.first_word_ms,
        Some(jarvis_protocol::Millis::new(1_000)),
        "{latency:?}"
    );
}

#[tokio::test]
async fn a_first_word_heard_after_the_turn_was_recorded_is_recorded_again() {
    let mut s = setup(vec![says(&["Bonjour."])], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    let turn_id = spoken(&mut s, "salut").await;
    s.sessions.flush().await;

    s.voice.emit(VoiceEvent::TtsStarted {
        turn_id: turn_id.clone(),
    });
    until(&mut s.events, |e| {
        matches!(e.event, Event::SpeechState { speaking: true })
    })
    .await;
    s.sessions.flush().await;
    assert_eq!(s.history.saves(), [turn_id.clone(), turn_id]);
    let recorded = s.history.session(&s.orchestrator.session().id).unwrap();
    assert_eq!(
        recorded.turns[0].latency.unwrap().first_word_ms,
        Some(jarvis_protocol::Millis::new(1_000))
    );
}

#[tokio::test]
async fn a_pause_keeps_the_conversation() {
    let mut s = setup(
        vec![says(&["un"]), says(&["deux"])],
        FakeTools::new(&[]),
        false,
    );
    turn(&mut s, "a").await;
    let before = s.orchestrator.session().id;
    handle(&s.orchestrator, Command::ListenPause).await;
    handle(&s.orchestrator, Command::ListenWake).await;
    turn(&mut s, "b").await;

    let session = s.orchestrator.session();
    assert_eq!(session.id, before);
    assert_eq!(session.turns.len(), 2);
    // The model read the turn before the pause.
    let request = s.model.requests().pop().unwrap();
    assert!(
        request.messages.iter().any(|m| fakes::text_of(m) == "un"),
        "{:?}",
        request.messages
    );
}

#[tokio::test]
async fn a_stop_closes_the_conversation_and_the_next_request_opens_a_new_one() {
    let mut s = setup(
        vec![says(&["un"]), says(&["deux"])],
        FakeTools::new(&[]),
        false,
    );
    turn(&mut s, "a").await;
    let closed = s.orchestrator.session().id;
    assert_eq!(
        handle(&s.orchestrator, Command::ListenStop).await,
        CommandOutcome::Accepted
    );
    assert_eq!(s.voice.listen_state(), ListenState::Idle);
    turn(&mut s, "b").await;

    let open = s.orchestrator.session();
    assert_ne!(open.id, closed);
    assert_eq!(open.turns.len(), 1);
    // The model did not read the closed conversation.
    let request = s.model.requests().pop().unwrap();
    assert!(
        !request.messages.iter().any(|m| fakes::text_of(m) == "un"),
        "{:?}",
        request.messages
    );
    // Both are in the history.
    s.sessions.flush().await;
    let CommandOutcome::Session { session } = handle(
        &s.orchestrator,
        Command::HistoryGet {
            session_id: closed.clone(),
        },
    )
    .await
    else {
        panic!("the closed session is not in the history");
    };
    assert_eq!(session.turns.len(), 1);
    assert_eq!(session.turns[0].output, "un");
}

#[tokio::test]
async fn a_stop_interrupts_the_running_turn_and_records_it() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, history, sessions) = with_engine(engine.clone());
    let turn_id = orchestrator.submit(ask("long")).await.unwrap();
    engine.send(EngineEvent::TextDelta("début".into()));
    until(&mut events, |e| matches!(e.event, Event::TurnDelta { .. })).await;

    orchestrator.close_session().await;
    let ended = until_ended(&mut events, &turn_id).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
    sessions.flush().await;
    let recorded = history.sessions();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].turns[0].status, TurnStatus::Interrupted);
    assert_eq!(recorded[0].turns[0].output, "début");
    assert_eq!(orchestrator.session().turns, Vec::<Turn>::new());
}

#[tokio::test]
async fn closing_a_session_without_turns_records_nothing() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    s.orchestrator.close_session().await;
    s.sessions.flush().await;
    assert_eq!(s.history.sessions(), Vec::<Session>::new());
}

/// Records each turn's context, answers « ok » at once.
#[derive(Default)]
struct RecordingEngine {
    contexts: Mutex<Vec<TurnContext>>,
}

#[async_trait]
impl Engine for RecordingEngine {
    fn run_turn(
        &self,
        context: TurnContext,
        _cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        self.contexts.lock().push(context);
        stream::iter([EngineEvent::TextDelta("ok".into()), done(TurnStatus::Done)]).boxed()
    }

    async fn register(&self, _plugin: PluginEngineSpec) -> Result<(), EngineError> {
        Ok(())
    }

    async fn unregister(&self, _plugin_id: &PluginId) {}

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

#[tokio::test]
async fn the_engine_reads_the_past_turns_without_a_copy() {
    let engine = Arc::new(RecordingEngine::default());
    let (orchestrator, mut events, _history, _sessions) = with_engine(engine.clone());
    for text in ["a", "b", "c"] {
        let turn_id = orchestrator.submit(ask(text)).await.unwrap();
        until_ended(&mut events, &turn_id).await;
    }
    let contexts = engine.contexts.lock();
    let lengths: Vec<_> = contexts.iter().map(|c| c.history.len()).collect();
    assert_eq!(
        lengths,
        [0, 1, 2],
        "the turns before, never the current one"
    );
    // The first turn handed to the second and third turns is the same
    // allocation: its text was not copied.
    assert!(Arc::ptr_eq(
        &contexts[1].history[0],
        &contexts[2].history[0]
    ));
    assert_eq!(contexts[2].history[1].input, ask("b"));
}

#[tokio::test]
async fn a_resumed_conversation_is_read_by_the_engine_without_a_copy() {
    let engine = Arc::new(RecordingEngine::default());
    let (orchestrator, mut events, _history, _sessions) = with_engine(engine.clone());
    let first = orchestrator.submit(ask("a")).await.unwrap();
    until_ended(&mut events, &first).await;
    let past = orchestrator.session().id;
    orchestrator.close_session().await;
    let other = orchestrator.submit(ask("b")).await.unwrap();
    until_ended(&mut events, &other).await;

    let resumed = handle(&orchestrator, Command::HistoryResume { session_id: past }).await;
    assert_eq!(resumed, CommandOutcome::Accepted);
    for text in ["c", "d"] {
        let turn_id = orchestrator.submit(ask(text)).await.unwrap();
        until_ended(&mut events, &turn_id).await;
    }
    let contexts = engine.contexts.lock();
    let lengths: Vec<_> = contexts.iter().map(|c| c.history.len()).collect();
    assert_eq!(
        lengths,
        [0, 0, 1, 2],
        "the resumed turns, then the new ones"
    );
    assert_eq!(contexts[2].history[0].input, ask("a"));
    // The resumed turn handed to both turns is one allocation.
    assert!(Arc::ptr_eq(
        &contexts[2].history[0],
        &contexts[3].history[0]
    ));
}

/// `push` dates the session at the start of a turn; its end dates
/// it again. Without that, a long turn leaves the conversation dated from
/// its start, and `history.list` orders overlapping conversations wrongly.
#[tokio::test]
async fn the_end_of_a_turn_dates_the_session() {
    let engine = Arc::new(DrivenEngine::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let clock = Arc::new(ManualClock::new());
    let orchestrator = support::setup_engine_clocked(
        engine.clone(),
        Arc::new(MockVoiceLink::default()),
        bus,
        false,
        Arc::new(SessionManager::new(Arc::new(MockSessionStore::new()))),
        Arc::new(FakeCards::default()),
        clock.clone(),
    );
    let turn_id = orchestrator.submit(ask("a")).await.unwrap();
    assert_eq!(
        orchestrator.session().updated_at_ms,
        jarvis_protocol::Timestamp::new(NOW_MS),
        "dated at the turn's start"
    );

    // The turn takes 30 s.
    clock.advance(30_000);
    engine.send(done(TurnStatus::Done));
    until_ended(&mut events, &turn_id).await;

    let session = orchestrator.session();
    assert_eq!(
        session.created_at_ms,
        jarvis_protocol::Timestamp::new(NOW_MS)
    );
    assert_eq!(
        session.updated_at_ms,
        jarvis_protocol::Timestamp::new(NOW_MS + 30_000),
        "the end of the turn dates the session again"
    );
}
