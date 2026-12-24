//! The history read back (EF-15): `history.list` by page,
//! `history.get` of the open or a recorded session, an unreadable history
//! refused, and a failed record written before the history is read.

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

use fakes::{FakeTools, says};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, EngineEvent, Event, PageSize, SessionId, TurnId,
    TurnStatus,
};
use sessions::{handle, turn, with_engine};
use support::{DrivenEngine, ask, done, setup, until};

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
    orchestrator.submit(ask("en cours")).await.unwrap();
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

/// The HUD's feed rebuilds a turn from `session_at`, then applies the
/// deltas numbered after its `seq`: a delta in both would show
/// twice, one in neither would be lost.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn session_at_holds_exactly_the_deltas_up_to_its_seq() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, _history, _sessions) = with_engine(engine.clone());
    orchestrator.submit(ask("longue réponse")).await.unwrap();
    let reader = {
        let orchestrator = Arc::clone(&orchestrator);
        tokio::spawn(async move {
            let mut read = Vec::new();
            for _ in 0..2_000 {
                read.push(orchestrator.session_at());
                tokio::task::yield_now().await;
            }
            read
        })
    };
    for word in 0..500 {
        engine.send(EngineEvent::TextDelta(format!("{word} ")));
    }
    engine.send(done(TurnStatus::Done));
    let seen = until(&mut events, |e| matches!(e.event, Event::TurnEnded { .. })).await;

    for (session, seq) in reader.await.unwrap() {
        let published: String = seen
            .iter()
            .filter(|e| e.seq <= seq)
            .filter_map(|e| match &e.event {
                Event::TurnDelta { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        let output = session.turns.last().map_or("", |turn| turn.output.as_str());
        assert_eq!(output, published, "at seq {seq}");
    }
}
