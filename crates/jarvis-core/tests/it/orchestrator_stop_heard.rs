//! A « stop » heard while Jarvis thinks (`voice.stop_heard`) ends that turn
//! ahead of its transcript, which is still heard whole (ADR-0188).

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::asked;
use crate::support::fakes;
use crate::support::orchestrator as support;

use asked::{Asked, ended};
use fakes::{Answer, FakeTools, says, text};
use jarvis_protocol::{
    Event, EventEnvelope, Lang, Timestamp, TurnId, UserInput, VoiceEvent, VoiceHealth,
};
use support::{NOW_MS, Setup, ask, eventually, said, setup, spoken_turn, until, until_ended, wake};

fn thinking() -> Answer {
    Answer::Hang(text(&[]))
}

fn stop_heard(turn_id: &TurnId, speech_start_ms: u64) -> VoiceEvent {
    VoiceEvent::StopHeard {
        turn_id: turn_id.clone(),
        speech_start_ms: Timestamp::new(speech_start_ms),
    }
}

/// A conversation that listens, its turns answering `answers`, voice off.
async fn listening(answers: Vec<Answer>) -> Setup {
    let mut s = setup(answers, FakeTools::new(&[]), false);
    // Its task goes on once the handle is dropped, until the orchestrator is.
    drop(s.orchestrator.listen().unwrap());
    wake(&s.orchestrator, &mut s.events).await;
    s
}

/// The next turn started, with its input.
async fn started(s: &mut Setup) -> (TurnId, UserInput) {
    let seen = until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;
    let envelope = seen.last().unwrap();
    let Event::TurnStarted { input, .. } = &envelope.event else {
        unreachable!("until stops on turn.started");
    };
    (envelope.turn_id.clone().unwrap(), input.clone())
}

/// A request said, and its turn, once the model thinks about it. Stopped before
/// the model is asked, the turn would leave its [`thinking`] answer to the next
/// one, which would never end.
async fn thinks(s: &mut Setup) -> TurnId {
    let asked = s.model.requests().len();
    s.voice.emit(said("Résume le mail.", Lang::Fr));
    let (turn, _) = started(s).await;
    eventually(|| s.model.requests().len() > asked).await;
    turn
}

fn voice(text: &str) -> UserInput {
    UserInput::Voice {
        text: text.into(),
        lang: Lang::Fr,
    }
}

/// Every event up to a marker sent after what the voice sent before.
async fn handled(s: &mut Setup) -> Vec<EventEnvelope> {
    // The voice's events are handled in order: this one comes last.
    s.voice.emit(VoiceEvent::Health {
        health: VoiceHealth::NoDevice,
    });
    until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::VoiceHealth { .. })
    })
    .await
}

#[tokio::test]
async fn a_stop_heard_while_jarvis_thinks_ends_the_turn_before_its_transcript() {
    let mut s = listening(vec![thinking()]).await;
    let turn = thinks(&mut s).await;
    assert_eq!(s.voice.started(), std::slice::from_ref(&turn));

    s.voice.emit(stop_heard(&turn, NOW_MS));
    let seen = until_ended(&mut s.events, &turn).await;
    assert!(ended(&seen, &turn), "{seen:?}");
}

#[tokio::test]
async fn the_transcript_of_a_stop_heard_stays_a_request_with_its_whole_text() {
    // The last is no word that takes a request back: only the cut as by hand
    // keeps it from being joined to the stopped one.
    for words in [
        "Arrête le minuteur.",
        "Stop le minuteur.",
        "Silence, donne l'heure.",
    ] {
        let mut s = listening(vec![thinking(), says(&["Arrêté."])]).await;
        let turn = thinks(&mut s).await;

        s.voice.emit(stop_heard(&turn, NOW_MS));
        until_ended(&mut s.events, &turn).await;
        // Begun soon enough to go on with the request, were it not cut by
        // hand: it is one of its own.
        s.voice.emit(said(words, Lang::Fr));
        let (next_turn, input) = started(&mut s).await;
        assert_eq!(input, voice(words));
        until_ended(&mut s.events, &next_turn).await;
    }
}

#[tokio::test]
async fn a_stop_heard_past_the_last_follow_up_window_still_has_its_request_heard() {
    let mut s = listening(vec![
        says(&["Un."]),
        says(&["Deux."]),
        says(&["Trois."]),
        thinking(),
        says(&["Arrêté."]),
    ])
    .await;
    for words in ["Un.", "Deux.", "Trois."] {
        spoken_turn(&mut s, words, Lang::Fr).await;
    }
    // The fourth closes the window: no other follows its turn.
    let turn = thinks(&mut s).await;

    s.voice.emit(stop_heard(&turn, NOW_MS));
    until_ended(&mut s.events, &turn).await;
    s.voice.emit(said("Arrête le minuteur.", Lang::Fr));
    let (next_turn, input) = started(&mut s).await;
    assert_eq!(input, voice("Arrête le minuteur."));
    until_ended(&mut s.events, &next_turn).await;
}

#[tokio::test]
async fn a_stop_heard_for_a_replaced_turn_or_begun_before_the_turn_ends_nothing() {
    let mut s = listening(vec![thinking(), thinking()]).await;
    let first = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    let second = s
        .orchestrator
        .submit(ask("quelle heure est-il"))
        .await
        .unwrap();
    until(&mut s.events, |envelope| {
        envelope.turn_id.as_ref() == Some(&second)
            && matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;
    let stops = s.voice.stops();

    s.voice.emit(stop_heard(&first, NOW_MS));
    s.voice.emit(stop_heard(&second, NOW_MS - 1));
    let seen = handled(&mut s).await;
    assert!(!ended(&seen, &second), "{seen:?}");
    assert_eq!(s.voice.stops(), stops);
}

#[tokio::test]
async fn a_stop_heard_once_its_turn_ended_stops_nothing() {
    let mut s = listening(vec![says(&["Midi."])]).await;
    let turn = s.orchestrator.submit(ask("quelle heure")).await.unwrap();
    until_ended(&mut s.events, &turn).await;
    // Its task ends just after `turn.ended`.
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    let stops = s.voice.stops();

    s.voice.emit(stop_heard(&turn, NOW_MS));
    handled(&mut s).await;
    assert_eq!(s.voice.stops(), stops);
    while let Ok(envelope) = s.events.try_recv() {
        assert!(!matches!(envelope.event, Event::TurnEnded { .. }));
    }
}

#[tokio::test(start_paused = true)]
async fn a_stop_heard_while_a_card_waits_is_left_to_its_transcript() {
    let mut s = Asked::start(true).await;
    let turn_id = s.turn_id.clone();
    s.hears(stop_heard(&turn_id, NOW_MS)).await;
    assert!(!ended(&s.seen(), &turn_id), "the card still waits");
    assert_eq!(s.cards.decided(), []);
}
