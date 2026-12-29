//! A sentence heard while Jarvis thinks or speaks is judged by the short
//! intent request: stop, pause, nothing or a new request. « stop » alone still
//! cuts without the model.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;

use fakes::{Answer, FakeTools, says, text};
use jarvis_protocol::{
    Event, Lang, ListenState, SpokenIntent, Timestamp, TurnStatus, VoiceEvent,
};
use support::{NOW_MS, Setup, ask, eventually, said, setup, until_ended, wake};

async fn thinking(answers: Vec<Answer>) -> (Setup, jarvis_protocol::TurnId) {
    let mut s = setup(answers, FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let turn = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    eventually(|| s.model.requests().len() == 1).await;
    while s.events.try_recv().is_ok() {}
    (s, turn)
}

#[tokio::test]
async fn a_judged_stop_ends_the_turn_through_the_short_request() {
    let (mut s, turn) = thinking(vec![Answer::Hang(text(&["Bonjour."]))]).await;
    s.judge.queue(Some(SpokenIntent::Stop));
    s.voice.emit(said("Tais-toi.", Lang::Fr));
    let ended = until_ended(&mut s.events, &turn).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
    assert_eq!(s.judge.calls(), [("Tais-toi.".to_owned(), Lang::Fr)]);
    assert!(s.voice.stops() >= 1);
}

#[tokio::test]
async fn a_judged_pause_pauses_listening_and_ends_the_turn() {
    let (mut s, turn) = thinking(vec![Answer::Hang(text(&["Bonjour."]))]).await;
    s.judge.queue(Some(SpokenIntent::Pause));
    s.voice.emit(said("Pause.", Lang::Fr));
    let ended = until_ended(&mut s.events, &turn).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
    eventually(|| s.orchestrator.listen_state() == ListenState::Paused).await;
}

#[tokio::test]
async fn a_judged_nothing_leaves_the_turn_running() {
    let (mut s, turn) = thinking(vec![Answer::Hang(text(&["Bonjour."]))]).await;
    s.judge.queue(Some(SpokenIntent::Nothing));
    s.voice.emit(said("Il fait beau.", Lang::Fr));
    eventually(|| !s.judge.calls().is_empty()).await;
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    assert_eq!(s.orchestrator.active_turn(), Some(turn.clone()));
    s.orchestrator.interrupt(&turn).await.unwrap();
}

#[tokio::test]
async fn a_judged_request_replaces_the_turn() {
    let (mut s, turn) = thinking(vec![
        Answer::Hang(text(&["Bonjour."])),
        says(&["Il est midi."]),
    ])
    .await;
    s.judge.queue(Some(SpokenIntent::Request));
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    let started = support::until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;
    let next = started.last().unwrap().turn_id.clone().unwrap();
    assert_ne!(next, turn);
    until_ended(&mut s.events, &next).await;
    assert_eq!(s.orchestrator.session().turns.len(), 2);
}

#[tokio::test]
async fn stop_alone_does_not_ask_the_short_request() {
    let (mut s, turn) = thinking(vec![Answer::Hang(text(&["Bonjour."]))]).await;
    s.voice.emit(said("Stop.", Lang::Fr));
    let ended = until_ended(&mut s.events, &turn).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
    assert!(s.judge.calls().is_empty());
}

#[tokio::test]
async fn a_judge_without_an_answer_leaves_the_turn_running() {
    let (mut s, turn) = thinking(vec![Answer::Hang(text(&["Bonjour."]))]).await;
    s.judge.queue(None);
    s.voice.emit(said("Tais-toi.", Lang::Fr));
    eventually(|| !s.judge.calls().is_empty()).await;
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    assert_eq!(s.orchestrator.active_turn(), Some(turn.clone()));
    s.orchestrator.interrupt(&turn).await.unwrap();
}

#[tokio::test]
async fn a_late_judge_answer_is_ignored_by_a_turn_started_since() {
    let mut s = setup(
        vec![
            Answer::Hang(Vec::new()),
            Answer::Hang(Vec::new()),
            says(&["Il est midi."]),
        ],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let first = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    eventually(|| s.model.requests().len() == 1).await;
    while s.events.try_recv().is_ok() {}

    let gate = s.judge.gate_next();
    s.judge.queue(Some(SpokenIntent::Stop));
    s.voice.emit(VoiceEvent::Final {
        text: "Tais-toi.".to_owned(),
        lang: Lang::Fr,
        speech_start_ms: Some(Timestamp::new(NOW_MS - 2_000)),
        speech_end_ms: Timestamp::new(NOW_MS - 1_000),
    });
    gate.called().await;

    s.orchestrator.interrupt(&first).await.unwrap();
    while s.events.try_recv().is_ok() {}
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    let started = support::until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;
    let second = started.last().unwrap().turn_id.clone().unwrap();
    eventually(|| s.model.requests().len() == 2).await;
    while s.events.try_recv().is_ok() {}

    s.judge.queue(Some(SpokenIntent::Request));
    gate.release();
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }

    s.voice.emit(said("à Paris", Lang::Fr));
    let joined = support::until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;
    let last = joined.last().unwrap();
    let Event::TurnStarted { input, .. } = &last.event else {
        unreachable!("the last event is the one waited for");
    };
    assert_eq!(input.text(), "Quelle heure est-il ? à Paris");
    let joined_id = last.turn_id.clone().unwrap();
    assert_ne!(joined_id, second);
    until_ended(&mut s.events, &joined_id).await;
}
