//! « stop » ends the turn it is said over, and only that one: the next
//! request, typed or said, runs to its end and is spoken, and a stop whose
//! transcript comes once the next turn runs leaves that turn alone.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use fakes::{Answer, FakeTools, says, text};
use jarvis_protocol::{
    Event, EventEnvelope, Lang, TurnId, TurnStatus, UserInput, VoiceEvent, VoiceHealth,
};
use support::{NOW_MS, Setup, ask, next, said, setup, until, until_ended, wake};

/// A conversation whose first turn is cut by « stop » while it answers,
/// the next turn answering `then`.
async fn stopped_first(then: Answer) -> (Setup, TurnId) {
    let mut s = setup(
        vec![Answer::Hang(text(&["Le mail parle de"])), then],
        FakeTools::new(&[]),
        true,
    );
    // Its task goes on once the handle is dropped, until the orchestrator is.
    drop(s.orchestrator.listen().unwrap());
    wake(&s.orchestrator, &mut s.events).await;
    let first = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    s.voice.emit(said("Stop.", Lang::Fr));
    let ended = until_ended(&mut s.events, &first).await;
    assert_eq!(status(&ended), Some(TurnStatus::Interrupted));
    (s, first)
}

fn status(events: &[EventEnvelope]) -> Option<TurnStatus> {
    events
        .iter()
        .rev()
        .find_map(|envelope| match envelope.event {
            Event::TurnEnded { status, .. } => Some(status),
            _ => None,
        })
}

/// The sentences of `turn` handed to the voice.
fn spoken_for(s: &Setup, turn: &TurnId) -> Vec<String> {
    s.voice
        .spoken()
        .into_iter()
        .filter(|(id, _, _)| id == turn)
        .map(|(_, text, _)| text)
        .collect()
}

#[tokio::test]
async fn a_request_typed_after_a_stop_is_answered_and_spoken_to_the_end() {
    let (mut s, _) = stopped_first(says(&["Il est midi. ", "Bonne journée."])).await;

    let next_turn = s
        .orchestrator
        .submit(ask("quelle heure est-il"))
        .await
        .unwrap();
    let ended = until_ended(&mut s.events, &next_turn).await;
    assert_eq!(status(&ended), Some(TurnStatus::Done));
    assert_eq!(
        spoken_for(&s, &next_turn),
        ["Il est midi.", "Bonne journée."]
    );
    assert!(s.voice.ended().contains(&next_turn));
}

#[tokio::test]
async fn a_request_said_after_a_stop_is_answered_and_spoken_to_the_end() {
    let (mut s, first) = stopped_first(says(&["Il est midi. ", "Bonne journée."])).await;

    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    let started = until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;
    let started = started.last().unwrap();
    assert_eq!(
        started.event,
        Event::TurnStarted {
            input: UserInput::Voice {
                text: "Quelle heure est-il ?".into(),
                lang: Lang::Fr,
            }
        }
    );
    let next_turn = started.turn_id.clone().unwrap();
    assert_ne!(next_turn, first);
    let ended = until_ended(&mut s.events, &next_turn).await;
    assert_eq!(status(&ended), Some(TurnStatus::Done));
    assert_eq!(
        spoken_for(&s, &next_turn),
        ["Il est midi.", "Bonne journée."]
    );
}

#[tokio::test]
async fn a_stop_heard_once_the_next_turn_runs_leaves_that_turn_alone() {
    let (mut s, _) = stopped_first(Answer::Hang(text(&["Il est"]))).await;
    let next_turn = s
        .orchestrator
        .submit(ask("quelle heure est-il"))
        .await
        .unwrap();
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    let stops = s.voice.stops();

    // Said over the first turn: its transcript comes late (a short word
    // read again after the utterance), once the next request runs.
    s.voice.emit(VoiceEvent::Final {
        text: "Stop.".into(),
        lang: Lang::Fr,
        speech_start_ms: jarvis_protocol::Timestamp::new(NOW_MS - 1),
        speech_end_ms: jarvis_protocol::Timestamp::new(NOW_MS - 1),
    });
    // The voice's events are handled in order: this one comes after it.
    s.voice.emit(VoiceEvent::Health {
        health: VoiceHealth::NoDevice,
    });
    let seen = until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::VoiceHealth { .. })
    })
    .await;
    assert_eq!(status(&seen), None, "{seen:?}");
    assert_eq!(s.voice.stops(), stops);

    // Said over it, a stop still ends it.
    s.voice.emit(said("Stop.", Lang::Fr));
    let ended = until_ended(&mut s.events, &next_turn).await;
    assert_eq!(status(&ended), Some(TurnStatus::Interrupted));
}
