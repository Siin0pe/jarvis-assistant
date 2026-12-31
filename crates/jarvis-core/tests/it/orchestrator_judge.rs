//! A sentence heard while Jarvis thinks or speaks is judged by the short
//! intent request: stop, pause, nothing or a new request. « stop » alone still
//! cuts without the model.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;

use std::time::Duration;

use fakes::{Answer, FakeTools, says, text};
use jarvis_core::ListenTimeouts;
use jarvis_protocol::{
    Event, EventEnvelope, Lang, ListenState, SpokenIntent, Timestamp, TurnStatus, VoiceEvent,
};
use support::{NOW_MS, Setup, ask, eventually, said, setup, until_ended, wake};
use tokio::sync::broadcast::Receiver;

const NOT_JUDGED: &str =
    "Je n'ai pas pu traiter ta phrase. Redis-la, ou dis « stop » pour m'arrêter.";
const NOT_TAKEN: &str = "Je n'ai pas pris ta phrase. Dis « Jarvis », puis ta demande.";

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
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    let after = std::iter::from_fn(|| s.events.try_recv().ok());
    let said: Vec<_> = ended
        .into_iter()
        .chain(after)
        .filter(|envelope| matches!(envelope.event, Event::Notice { .. }))
        .collect();
    assert!(said.is_empty(), "no phrase of Jarvis's: {said:?}");
}

#[tokio::test]
async fn a_judged_nothing_leaves_the_turn_running() {
    let (s, turn) = thinking(vec![Answer::Hang(text(&["Bonjour."]))]).await;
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

/// A turn that still thinks once the window after « Jarvis » ended: what is
/// said then starts outside a window.
#[tokio::test(start_paused = true)]
async fn a_judged_request_is_heard_once_the_window_ended() {
    let (mut s, turn) = thinking(vec![
        Answer::Hang(text(&["Bonjour."])),
        says(&["Il est midi."]),
    ])
    .await;
    outlive_the_window().await;
    s.judge.queue(Some(SpokenIntent::Request));
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    let started = support::until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;
    let next = started.last().unwrap().turn_id.clone().unwrap();
    assert_ne!(next, turn);
    until_ended(&mut s.events, &next).await;
}

#[tokio::test(start_paused = true)]
async fn a_judged_nothing_outside_a_window_starts_no_request() {
    let (s, turn) = thinking(vec![Answer::Hang(text(&["Bonjour."]))]).await;
    outlive_the_window().await;
    s.judge.queue(Some(SpokenIntent::Nothing));
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice.emit(said("Il fait beau.", Lang::Fr));
    eventually(|| !s.judge.calls().is_empty()).await;
    settle().await;
    assert_eq!(s.orchestrator.active_turn(), Some(turn.clone()));
    assert_eq!(s.orchestrator.session().turns.len(), 1);
    s.orchestrator.interrupt(&turn).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_judge_that_never_answers_is_given_up_and_said_on_screen() {
    let (mut s, turn) = thinking(vec![Answer::Hang(text(&["Bonjour."]))]).await;
    let _never_released = s.judge.gate_next();
    s.voice.emit(said("Tais-toi.", Lang::Fr));
    assert_eq!(notice(&mut s.events).await, NOT_JUDGED);
    assert_eq!(s.orchestrator.active_turn(), Some(turn.clone()));
    s.orchestrator.interrupt(&turn).await.unwrap();
}

/// Each sentence is answered in the order spoken: the turn the first one
/// starts does not make the second one late.
#[tokio::test]
async fn a_second_request_judged_after_the_first_replaces_its_turn() {
    let (mut s, _turn) = thinking(vec![
        Answer::Hang(Vec::new()),
        Answer::Hang(Vec::new()),
        says(&["Il est midi."]),
    ])
    .await;
    let first_gate = s.judge.gate_next();
    let second_gate = s.judge.gate_next();
    s.voice.emit(said_earlier("Ouvre le mail.", 2_000));
    first_gate.called().await;
    s.voice.emit(said_earlier("Quelle heure est-il ?", 1_000));
    second_gate.called().await;
    first_gate.release();
    eventually(|| s.model.requests().len() == 2).await;
    second_gate.release();
    eventually(|| s.model.requests().len() == 3).await;
    assert_eq!(s.orchestrator.session().turns.len(), 3);
}

#[tokio::test]
async fn an_older_request_judged_after_a_newer_stop_starts_nothing() {
    let (mut s, turn) = thinking(vec![Answer::Hang(text(&["Bonjour."]))]).await;
    let older = s.judge.gate_next();
    s.judge.queue(Some(SpokenIntent::Request));
    s.judge.queue(Some(SpokenIntent::Stop));
    s.voice.emit(said_earlier("Ouvre le mail.", 2_000));
    older.called().await;
    s.voice.emit(said_earlier("Tais-toi.", 1_000));
    until_ended(&mut s.events, &turn).await;
    older.release();
    settle().await;
    assert_eq!(s.orchestrator.session().turns.len(), 1);
}

/// The first sentence's answer leaves the second one's utterance alone,
/// still under way.
#[tokio::test(start_paused = true)]
async fn an_answer_leaves_the_next_utterance_to_be_heard() {
    let (mut s, turn) = thinking(vec![
        Answer::Hang(text(&["Bonjour."])),
        says(&["Il est midi."]),
    ])
    .await;
    let gate = s.judge.gate_next();
    s.judge.queue(Some(SpokenIntent::Nothing));
    s.voice.emit(said("Il fait beau.", Lang::Fr));
    gate.called().await;
    // Begun in the window, ended once it closed.
    s.voice.emit(VoiceEvent::SpeechStart);
    settle().await;
    gate.release();
    settle().await;
    outlive_the_window().await;
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    let started = support::until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;
    assert_ne!(started.last().unwrap().turn_id, Some(turn));
}

/// The bound on requests without « Jarvis » (ADR-0097) holds over a turn
/// too, and the sentence it refuses is told.
#[tokio::test(start_paused = true)]
async fn a_judged_request_past_the_bound_is_refused_on_screen() {
    let answers = (0..5).map(|_| Answer::Hang(Vec::new())).collect();
    let (mut s, _turn) = thinking(answers).await;
    outlive_the_window().await;
    for heard in 2..=5 {
        s.voice.emit(VoiceEvent::SpeechStart);
        s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
        eventually(|| s.model.requests().len() == heard).await;
    }
    while s.events.try_recv().is_ok() {}
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice.emit(said("Ouvre le mail.", Lang::Fr));
    assert_eq!(notice(&mut s.events).await, NOT_TAKEN);
    assert_eq!(s.orchestrator.session().turns.len(), 5);
}

/// Lets the tasks of the voice's events and of the judge run.
async fn settle() {
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
}

/// Past the window a wake opens (`idleTimeoutMs`, 8 s).
async fn outlive_the_window() {
    settle().await;
    tokio::time::advance(ListenTimeouts::default().idle + Duration::from_millis(1)).await;
    settle().await;
}

/// `text` whose speech ended `ago_ms` before the core's clock.
fn said_earlier(text: &str, ago_ms: u64) -> VoiceEvent {
    VoiceEvent::Final {
        text: text.to_owned(),
        lang: Lang::Fr,
        speech_start_ms: Some(Timestamp::new(NOW_MS - ago_ms - 500)),
        speech_end_ms: Timestamp::new(NOW_MS - ago_ms),
    }
}

async fn notice(events: &mut Receiver<EventEnvelope>) -> String {
    let seen = support::until(events, |envelope| {
        matches!(envelope.event, Event::Notice { .. })
    })
    .await;
    match &seen.last().unwrap().event {
        Event::Notice { notice } => {
            assert!(!notice.spoken, "shown only");
            notice.text.clone()
        }
        _ => unreachable!(),
    }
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
    assert_eq!(s.judge.calls(), Vec::new());
}

#[tokio::test]
async fn a_judge_without_an_answer_leaves_the_turn_running() {
    let (mut s, turn) = thinking(vec![Answer::Hang(text(&["Bonjour."]))]).await;
    s.judge.queue(None);
    s.voice.emit(said("Tais-toi.", Lang::Fr));
    assert_eq!(notice(&mut s.events).await, NOT_JUDGED);
    assert_eq!(s.orchestrator.active_turn(), Some(turn.clone()));
    s.orchestrator.interrupt(&turn).await.unwrap();
}

#[tokio::test]
async fn a_late_judge_answer_is_ignored_by_a_turn_started_since() {
    let mut s = setup(
        vec![Answer::Hang(Vec::new()), Answer::Hang(Vec::new())],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let first = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    eventually(|| s.model.requests().len() == 1).await;
    while s.events.try_recv().is_ok() {}

    let gate = s.judge.gate_next();
    // A pause, which nothing but the judge's age check holds back: a late
    // stop would spare the newer turn by itself.
    s.judge.queue(Some(SpokenIntent::Pause));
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

    gate.release();
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    assert_eq!(s.orchestrator.active_turn(), Some(second.clone()));
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    s.orchestrator.interrupt(&second).await.unwrap();
}
