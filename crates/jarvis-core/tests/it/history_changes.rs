//! The history changed (EF-15): `history.resume` continues a past
//! conversation, the next turn reading its turns; `history.delete` removes
//! one and its turns from the store, the open one closed first, and never
//! lets a write still under way record it again.

use crate::support::fakes;
use crate::support::orchestrator as support;
use crate::support::sessions;

use std::sync::Arc;
use std::time::Duration;

use fakes::{FakeTools, says};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, EngineEvent, Event, Exchange, Lang,
    RECENT_EXCHANGES_MAX, SessionId, TurnStatus,
};
use sessions::{handle, turn, with_engine};
use support::{DrivenEngine, ask, done, next, setup, spoken_turn, until, until_ended, wake};

fn unknown(session_id: &SessionId) -> CommandOutcome {
    CommandOutcome::Rejected {
        error: CommandError::UnknownSession {
            session_id: session_id.clone(),
        },
    }
}

#[tokio::test]
async fn a_resumed_conversation_is_continued_and_its_next_turn_reads_it() {
    let mut s = setup(
        vec![says(&["un"]), says(&["deux"]), says(&["trois"])],
        FakeTools::new(&[]),
        false,
    );
    turn(&mut s, "a").await;
    let past = s.orchestrator.session().id;
    handle(&s.orchestrator, Command::ListenStop).await;
    turn(&mut s, "b").await;
    let other = s.orchestrator.session().id;

    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryResume {
                session_id: past.clone()
            }
        )
        .await,
        CommandOutcome::Accepted
    );
    turn(&mut s, "c").await;

    let open = s.orchestrator.session();
    assert_eq!(open.id, past);
    assert_eq!(open.turns.len(), 2);
    assert_eq!(open.turns[1].output, "trois");
    // The model read the resumed conversation, not the one left.
    let request = s.model.requests().pop().unwrap();
    let texts: Vec<_> = request.messages.iter().map(fakes::text_of).collect();
    assert!(texts.iter().any(|t| t == "un"), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "deux"), "{texts:?}");
    // The new turn went into the recorded conversation, after its first.
    s.sessions.flush().await;
    let recorded = s.history.session(&past).unwrap();
    let outputs: Vec<_> = recorded.turns.iter().map(|t| t.output.as_str()).collect();
    assert_eq!(outputs, ["un", "trois"]);
    assert_eq!(s.history.session(&other).unwrap().turns.len(), 1);
}

#[tokio::test]
async fn resuming_the_open_conversation_changes_nothing() {
    let mut s = setup(vec![says(&["un"])], FakeTools::new(&[]), false);
    turn(&mut s, "a").await;
    let open = s.orchestrator.session();
    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryResume {
                session_id: open.id.clone()
            }
        )
        .await,
        CommandOutcome::Accepted
    );
    assert_eq!(s.orchestrator.session(), open);
}

#[tokio::test]
async fn resuming_an_unknown_conversation_leaves_the_running_turn_alone() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, _history, _sessions) = with_engine(engine.clone());
    let turn_id = orchestrator.submit(ask("long")).await.unwrap();
    let missing = SessionId::new("missing");

    assert_eq!(
        handle(
            &orchestrator,
            Command::HistoryResume {
                session_id: missing.clone()
            }
        )
        .await,
        unknown(&missing)
    );
    // Checked before any side effect: the turn still runs and ends done.
    assert_eq!(orchestrator.active_turn(), Some(turn_id.clone()));
    engine.send(EngineEvent::TextDelta("fin".into()));
    engine.send(done(TurnStatus::Done));
    let ended = until_ended(&mut events, &turn_id).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Done,
            ..
        }
    ));
}

#[tokio::test]
async fn resuming_interrupts_the_running_turn_first() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, history, sessions) = with_engine(engine.clone());
    let first = orchestrator.submit(ask("a")).await.unwrap();
    engine.send(done(TurnStatus::Done));
    until_ended(&mut events, &first).await;
    let past = orchestrator.session().id;
    orchestrator.close_session().await;
    let running = orchestrator.submit(ask("long")).await.unwrap();
    engine.send(EngineEvent::TextDelta("début".into()));
    until(&mut events, |e| matches!(e.event, Event::TurnDelta { .. })).await;

    assert_eq!(
        handle(
            &orchestrator,
            Command::HistoryResume {
                session_id: past.clone()
            }
        )
        .await,
        CommandOutcome::Accepted
    );
    let ended = until_ended(&mut events, &running).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
    assert_eq!(orchestrator.session().id, past);
    assert_eq!(orchestrator.active_turn(), None);
    // The interrupted turn stays in the conversation it belonged to.
    sessions.flush().await;
    assert_eq!(history.sessions().len(), 2);
}

#[tokio::test]
async fn a_deleted_conversation_leaves_the_store_with_its_turns() {
    let mut s = setup(
        vec![says(&["un"]), says(&["deux"])],
        FakeTools::new(&[]),
        false,
    );
    turn(&mut s, "a").await;
    let gone = s.orchestrator.session().id;
    handle(&s.orchestrator, Command::ListenStop).await;
    turn(&mut s, "b").await;
    let open = s.orchestrator.session();

    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryDelete {
                session_id: gone.clone()
            }
        )
        .await,
        CommandOutcome::Accepted
    );
    assert_eq!(s.history.session(&gone), None);
    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryGet {
                session_id: gone.clone()
            }
        )
        .await,
        unknown(&gone)
    );
    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryDelete {
                session_id: gone.clone()
            }
        )
        .await,
        unknown(&gone),
        "already deleted"
    );
    // The conversation in progress is untouched.
    assert_eq!(s.orchestrator.session(), open);
}

#[tokio::test]
async fn deleting_the_open_conversation_closes_it_first() {
    let mut s = setup(
        vec![says(&["un"]), says(&["deux"])],
        FakeTools::new(&[]),
        false,
    );
    turn(&mut s, "a").await;
    let open = s.orchestrator.session().id;

    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryDelete {
                session_id: open.clone()
            }
        )
        .await,
        CommandOutcome::Accepted
    );
    assert_ne!(s.orchestrator.session().id, open);
    turn(&mut s, "b").await;
    s.sessions.flush().await;
    assert_eq!(s.history.session(&open), None, "never recorded again");
    let request = s.model.requests().pop().unwrap();
    assert!(
        !request.messages.iter().any(|m| fakes::text_of(m) == "un"),
        "the next request starts a new conversation"
    );
}

#[tokio::test]
async fn an_empty_open_conversation_is_unknown_to_delete() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    let open = s.orchestrator.session().id;
    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryDelete {
                session_id: open.clone()
            }
        )
        .await,
        unknown(&open)
    );
    assert_eq!(s.orchestrator.session().id, open);
}

#[tokio::test]
async fn a_conversation_deleted_while_its_record_is_written_stays_deleted() {
    let mut s = setup(vec![says(&["un"])], FakeTools::new(&[]), false);
    let release = s.history.hold_next_save();
    turn(&mut s, "a").await;
    let gone = s.orchestrator.session().id;
    handle(&s.orchestrator, Command::ListenStop).await;
    let orchestrator = Arc::clone(&s.orchestrator);
    let target = gone.clone();
    let delete = tokio::spawn(async move {
        handle(&orchestrator, Command::HistoryDelete { session_id: target }).await
    });
    // The delete is asked while the turn's record is held, as on a slow disk.
    tokio::time::sleep(Duration::from_millis(100)).await;
    release.send(()).unwrap();

    assert_eq!(delete.await.unwrap(), CommandOutcome::Accepted);
    s.sessions.flush().await;
    assert_eq!(s.history.session(&gone), None);
}

#[tokio::test]
async fn a_history_that_cannot_be_changed_is_refused_without_its_reason() {
    let mut s = setup(vec![says(&["un"])], FakeTools::new(&[]), false);
    turn(&mut s, "a").await;
    s.sessions.flush().await;
    let past = s.orchestrator.session().id;
    handle(&s.orchestrator, Command::ListenStop).await;
    s.history.fail(true);
    let unavailable = CommandOutcome::Rejected {
        error: CommandError::HistoryUnavailable,
    };
    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryDelete {
                session_id: past.clone()
            }
        )
        .await,
        unavailable
    );
    let open = s.orchestrator.session().id;
    assert_eq!(
        handle(&s.orchestrator, Command::HistoryResume { session_id: past }).await,
        unavailable
    );
    assert_eq!(s.orchestrator.session().id, open, "nothing was resumed");
}

#[tokio::test]
async fn the_open_conversation_is_kept_when_the_store_cannot_delete_it() {
    let mut s = setup(
        vec![says(&["un"]), says(&["deux"])],
        FakeTools::new(&[]),
        false,
    );
    turn(&mut s, "a").await;
    s.sessions.flush().await;
    let open = s.orchestrator.session();
    s.history.fail(true);

    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryDelete {
                session_id: open.id.clone()
            }
        )
        .await,
        CommandOutcome::Rejected {
            error: CommandError::HistoryUnavailable
        }
    );
    assert_eq!(s.orchestrator.session(), open, "opened again as it was");
    s.history.fail(false);
    turn(&mut s, "b").await;
    s.sessions.flush().await;
    assert_eq!(s.history.session(&open.id).unwrap().turns.len(), 2);
}

#[tokio::test]
async fn a_failed_delete_keeps_the_turns_still_to_be_written() {
    let mut s = setup(vec![says(&["un"])], FakeTools::new(&[]), false);
    s.history.fail(true);
    turn(&mut s, "a").await;
    s.sessions.flush().await;
    let past = s.orchestrator.session().id;
    handle(&s.orchestrator, Command::ListenStop).await;

    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryDelete {
                session_id: past.clone()
            }
        )
        .await,
        CommandOutcome::Rejected {
            error: CommandError::HistoryUnavailable
        }
    );
    // The disk is back: the turn that waited is written, not lost.
    s.history.fail(false);
    s.sessions.flush().await;
    assert_eq!(s.history.session(&past).unwrap().turns[0].output, "un");
}

#[tokio::test]
async fn a_conversation_deleted_while_it_is_resumed_stays_deleted() {
    let mut s = setup(
        vec![says(&["un"]), says(&["deux"]), says(&["trois"])],
        FakeTools::new(&[]),
        false,
    );
    turn(&mut s, "a").await;
    let past = s.orchestrator.session().id;
    handle(&s.orchestrator, Command::ListenStop).await;
    // A write held, as on a slow disk: the resume's read waits behind it.
    let release = s.history.hold_next_save();
    turn(&mut s, "b").await;
    let resume = {
        let orchestrator = Arc::clone(&s.orchestrator);
        let session_id = past.clone();
        tokio::spawn(
            async move { handle(&orchestrator, Command::HistoryResume { session_id }).await },
        )
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    let delete = {
        let orchestrator = Arc::clone(&s.orchestrator);
        let session_id = past.clone();
        tokio::spawn(
            async move { handle(&orchestrator, Command::HistoryDelete { session_id }).await },
        )
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    release.send(()).unwrap();
    assert_eq!(resume.await.unwrap(), CommandOutcome::Accepted);
    assert_eq!(delete.await.unwrap(), CommandOutcome::Accepted);

    assert_ne!(s.orchestrator.session().id, past, "not left open");
    turn(&mut s, "c").await;
    s.sessions.flush().await;
    assert_eq!(s.history.session(&past), None, "never recorded again");
}

#[tokio::test]
async fn a_replaced_session_publishes_its_last_exchanges() {
    let answers = ["r1", "r2", "r3", "r4", "r5", "r6", "other"]
        .into_iter()
        .map(|text| says(&[text]))
        .collect();
    let mut s = setup(answers, FakeTools::new(&[]), false);
    let mut ids = Vec::new();
    for i in 1..=6 {
        ids.push(turn(&mut s, &format!("q{i}")).await);
    }
    let past = s.orchestrator.session().id;

    // Closing the session publishes an empty list.
    handle(&s.orchestrator, Command::ListenStop).await;
    let closed = until(&mut s.events, |e| {
        matches!(e.event, Event::SessionChanged { .. })
    })
    .await
    .pop()
    .unwrap();
    assert_eq!(closed.turn_id, None);
    assert_eq!(
        closed.event,
        Event::SessionChanged {
            exchanges: Vec::new()
        }
    );

    // Another session with a turn, then resuming `past` publishes its last 5 exchanges.
    turn(&mut s, "other").await;
    let other = s.orchestrator.session().id;
    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryResume {
                session_id: past.clone()
            }
        )
        .await,
        CommandOutcome::Accepted
    );
    let resumed = until(&mut s.events, |e| {
        matches!(e.event, Event::SessionChanged { .. })
    })
    .await
    .pop()
    .unwrap();
    assert_eq!(resumed.turn_id, None);
    let expected: Vec<Exchange> = (2..=6)
        .map(|i| Exchange {
            turn_id: ids[i - 1].clone(),
            request: Some(format!("q{i}")),
            answer: format!("r{i}"),
            lang: Lang::Fr,
        })
        .collect();
    assert_eq!(expected.len(), RECENT_EXCHANGES_MAX);
    assert_eq!(
        resumed.event,
        Event::SessionChanged {
            exchanges: expected
        }
    );

    // Deleting a past (not open) session publishes nothing.
    while s.events.try_recv().is_ok() {}
    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryDelete { session_id: other }
        )
        .await,
        CommandOutcome::Accepted
    );
    assert!(s.events.try_recv().is_err());
}

#[tokio::test]
async fn a_deleted_session_leaves_no_exchange() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, _history, _sessions) = with_engine(engine.clone());
    let running = orchestrator.submit(ask("en cours")).await.unwrap();
    engine.send(EngineEvent::TextDelta("début".into()));
    until(&mut events, |e| matches!(e.event, Event::TurnDelta { .. })).await;
    let open = orchestrator.session().id;

    assert_eq!(
        handle(&orchestrator, Command::HistoryDelete { session_id: open }).await,
        CommandOutcome::Accepted
    );
    // `turn.ended` always precedes `session.changed`.
    let ended = until_ended(&mut events, &running).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
    let changed = next(&mut events).await;
    assert_eq!(changed.turn_id, None);
    assert_eq!(
        changed.event,
        Event::SessionChanged {
            exchanges: Vec::new()
        }
    );
}

#[tokio::test]
async fn a_failed_delete_publishes_them_again() {
    let mut s = setup(vec![says(&["answer"])], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    // Spoken in English under French settings: the exchange keeps the turn's language.
    let turn_id = spoken_turn(&mut s, "question", Lang::En).await;
    s.sessions.flush().await;
    let open = s.orchestrator.session().id;
    s.history.fail(true);
    while s.events.try_recv().is_ok() {}

    assert_eq!(
        handle(&s.orchestrator, Command::HistoryDelete { session_id: open }).await,
        CommandOutcome::Rejected {
            error: CommandError::HistoryUnavailable
        }
    );
    let cleared = next(&mut s.events).await;
    assert_eq!(
        cleared.event,
        Event::SessionChanged {
            exchanges: Vec::new()
        }
    );
    let reopened = next(&mut s.events).await;
    assert_eq!(
        reopened.event,
        Event::SessionChanged {
            exchanges: vec![Exchange {
                turn_id,
                request: Some("question".into()),
                answer: "answer".into(),
                lang: Lang::En,
            }]
        }
    );
}
