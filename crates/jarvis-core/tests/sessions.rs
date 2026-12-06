//! Sessions (JAR-9; EF-15, EF-26, EF-27): each turn recorded once it ends,
//! one turn per write and in order, off the turn's way; a pause keeps the
//! conversation and a stop closes it; the history read back; the engine
//! given the past turns without copying them.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use fakes::{FakeTools, says};
use futures::stream::{self, BoxStream, StreamExt};
use jarvis_core::{EventBus, Orchestrator, SessionManager};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Engine, EngineError, EngineEvent, Event, Lang,
    ListenState, PageSize, PluginEngineSpec, PluginId, PluginNoticeMessage, Session, SessionId,
    Turn, TurnContext, TurnId, TurnStatus, VoiceEvent,
};
use parking_lot::Mutex;
use support::{DrivenEngine, NOW_MS, ask, done, setup, until, until_ended};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

async fn handle(orchestrator: &Orchestrator, command: Command) -> CommandOutcome {
    orchestrator.try_handle(command).await.unwrap()
}

/// Says `text`, its speech ended one second before the clock's time, and
/// waits for the turn's end: its first word is heard exactly 1,000 ms after.
async fn spoken(s: &mut support::Setup, text: &str) -> TurnId {
    s.voice.emit(VoiceEvent::Final {
        text: text.into(),
        lang: Lang::Fr,
        speech_end_ms: NOW_MS - 1_000,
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
async fn turn(s: &mut support::Setup, text: &str) -> TurnId {
    let turn_id = s.orchestrator.submit(ask(text)).await;
    until_ended(&mut s.events, &turn_id).await;
    turn_id
}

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
    assert_eq!(latency.first_word_ms, Some(1_000), "{latency:?}");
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
        Some(1_000)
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
    let turn_id = orchestrator.submit(ask("long")).await;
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

#[tokio::test]
async fn history_lists_the_recorded_sessions_by_page() {
    let mut s = setup(
        vec![says(&["un"]), says(&["deux"])],
        FakeTools::new(&[]),
        false,
    );
    turn(&mut s, "première").await;
    s.orchestrator.close_session().await;
    turn(&mut s, "seconde").await;
    s.sessions.flush().await;

    let CommandOutcome::Sessions { sessions, next } = handle(
        &s.orchestrator,
        Command::HistoryList {
            query: None,
            after: None,
            limit: PageSize::new(1).unwrap(),
        },
    )
    .await
    else {
        panic!("no page");
    };
    assert_eq!(sessions.len(), 1);
    let CommandOutcome::Sessions { sessions: rest, .. } = handle(
        &s.orchestrator,
        Command::HistoryList {
            query: None,
            after: next,
            limit: PageSize::new(1).unwrap(),
        },
    )
    .await
    else {
        panic!("no second page");
    };
    let mut previews = [sessions[0].preview.clone(), rest[0].preview.clone()];
    previews.sort();
    assert_eq!(previews, ["première", "seconde"]);

    let CommandOutcome::Sessions { sessions, .. } = handle(
        &s.orchestrator,
        Command::HistoryList {
            query: Some("SECONDE".into()),
            after: None,
            limit: PageSize::MAX,
        },
    )
    .await
    else {
        panic!("no search");
    };
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].preview, "seconde");
}

#[tokio::test]
async fn history_get_shows_the_open_session_with_its_running_turn() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, _history, _sessions) = with_engine(engine.clone());
    orchestrator.submit(ask("en cours")).await;
    engine.send(EngineEvent::TextDelta("début".into()));
    until(&mut events, |e| matches!(e.event, Event::TurnDelta { .. })).await;

    let open = orchestrator.session().id;
    let CommandOutcome::Session { session } = handle(
        &orchestrator,
        Command::HistoryGet {
            session_id: open.clone(),
        },
    )
    .await
    else {
        panic!("the open session is not shown");
    };
    assert_eq!(session.turns[0].status, TurnStatus::Running);
    assert_eq!(session.turns[0].output, "début");
    engine.send(done(TurnStatus::Done));
}

#[tokio::test]
async fn history_get_refuses_an_unknown_session() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    let session_id = SessionId::new("never");
    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryGet {
                session_id: session_id.clone()
            }
        )
        .await,
        CommandOutcome::Rejected {
            error: CommandError::UnknownSession { session_id }
        }
    );
}

#[tokio::test]
async fn a_history_that_cannot_be_read_is_refused_without_its_reason() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    s.history.fail(true);
    let unavailable = CommandOutcome::Rejected {
        error: CommandError::HistoryUnavailable,
    };
    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryList {
                query: None,
                after: None,
                limit: PageSize::new(10).unwrap()
            }
        )
        .await,
        unavailable
    );
    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryGet {
                session_id: SessionId::new("other")
            }
        )
        .await,
        unavailable
    );
}

#[tokio::test]
async fn a_failed_record_does_not_stop_the_conversation() {
    let mut s = setup(
        vec![says(&["un"]), says(&["deux"])],
        FakeTools::new(&[]),
        false,
    );
    s.history.fail(true);
    let first = turn(&mut s, "a").await;
    s.sessions.flush().await;
    assert_eq!(s.history.saves(), Vec::<TurnId>::new());
    s.history.fail(false);
    let second = turn(&mut s, "b").await;
    s.sessions.flush().await;
    // The failed record was tried again, before the next one.
    assert_eq!(s.history.saves(), [first, second]);
    assert_eq!(s.orchestrator.session().turns.len(), 2);
}

#[tokio::test]
async fn a_failed_record_is_tried_again_before_the_history_is_read() {
    let mut s = setup(vec![says(&["un"])], FakeTools::new(&[]), false);
    s.history.fail(true);
    turn(&mut s, "a").await;
    s.sessions.flush().await;
    let closed = s.orchestrator.session().id;
    handle(&s.orchestrator, Command::ListenStop).await;
    // The disk is back: reading the history writes the turn first.
    s.history.fail(false);
    let CommandOutcome::Session { session } =
        handle(&s.orchestrator, Command::HistoryGet { session_id: closed }).await
    else {
        panic!("the failed turn was lost with its session");
    };
    assert_eq!(session.turns[0].output, "un");
}

#[tokio::test]
async fn a_session_closed_while_its_record_waits_is_in_the_history() {
    let mut s = setup(vec![says(&["un"])], FakeTools::new(&[]), false);
    let release = s.history.hold_next_save();
    turn(&mut s, "a").await;
    let closed = s.orchestrator.session().id;
    handle(&s.orchestrator, Command::ListenStop).await;
    let orchestrator = Arc::clone(&s.orchestrator);
    let get = tokio::spawn(async move {
        handle(&orchestrator, Command::HistoryGet { session_id: closed }).await
    });
    // The history is asked while the record is held, as on a slow disk.
    tokio::time::sleep(Duration::from_millis(100)).await;
    release.send(()).unwrap();
    let CommandOutcome::Session { session } = get.await.unwrap() else {
        panic!("the history was read before the closed session's record");
    };
    assert_eq!(session.turns[0].output, "un");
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
        let turn_id = orchestrator.submit(ask(text)).await;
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

/// An orchestrator over `engine`, voice off, with its history store.
fn with_engine(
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
