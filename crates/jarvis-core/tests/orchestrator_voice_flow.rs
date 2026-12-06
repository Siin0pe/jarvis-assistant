//! A spoken conversation from end to end, on the fake voice (JAR-111): the
//! wake word, a request, its answer spoken, a follow-up without the wake
//! word, and a barge-in that ends the turn within 200 ms (§6.2). Every
//! event of a turn carries its id (ENF-10).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use std::time::{Duration, Instant};

use fakes::{Answer, FakeTools, says, text};
use jarvis_protocol::{
    Event, EventEnvelope, Lang, ListenState, TurnId, TurnStatus, UserInput, VoiceEvent,
};
use support::{Setup, next, said, setup, until, until_ended};

/// §6.2: a barge-in ends the turn within this.
const INTERRUPTION: Duration = Duration::from_millis(200);

/// Says `text` and returns the turn it starts.
async fn request(s: &mut Setup, text: &str) -> TurnId {
    s.voice.emit(said(text, Lang::Fr));
    let started = next(&mut s.events).await;
    assert_eq!(
        started.event,
        Event::TurnStarted {
            input: UserInput::Voice {
                text: text.into(),
                lang: Lang::Fr
            }
        }
    );
    started.turn_id.unwrap()
}

/// Every event of the turn carries its id (ENF-10).
fn all_of_turn(events: &[EventEnvelope], turn_id: &TurnId) {
    for envelope in events {
        let of_turn = matches!(
            envelope.event,
            Event::TurnDelta { .. }
                | Event::TurnEnded { .. }
                | Event::TurnWorking
                | Event::SpeechState { .. }
        );
        if of_turn {
            assert_eq!(envelope.turn_id.as_ref(), Some(turn_id), "{envelope:?}");
        }
    }
}

/// The voice starts speaking `turn_id`, as the speaker reports it.
async fn sounds(s: &mut Setup, turn_id: &TurnId) -> Vec<EventEnvelope> {
    s.voice.emit(VoiceEvent::TtsStarted {
        turn_id: turn_id.clone(),
    });
    until(&mut s.events, |envelope| {
        envelope.event == Event::SpeechState { speaking: true }
    })
    .await
}

#[tokio::test]
async fn wake_ask_hear_follow_up_and_cut() {
    let mut s = setup(
        vec![
            says(&["Il est 9 h 30. ", "Bonne journée."]),
            Answer::Hang(text(&["À Tokyo, il est 17 h 30. Et demain"])),
        ],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();

    // « Jarvis »: the conversation opens.
    s.voice.emit(VoiceEvent::Wake);
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ListenState {
            state: ListenState::Active
        }
    );

    // A request, answered: its last sentence still sounds once the turn
    // has ended.
    let first = request(&mut s, "Quelle heure est-il ?").await;
    let mut seen = until_ended(&mut s.events, &first).await;
    seen.extend(sounds(&mut s, &first).await);
    s.voice.emit(VoiceEvent::TtsEnded {
        turn_id: first.clone(),
    });
    seen.extend(
        until(&mut s.events, |envelope| {
            envelope.event == Event::SpeechState { speaking: false }
        })
        .await,
    );
    all_of_turn(&seen, &first);
    let spoken: Vec<String> = s.voice.spoken().into_iter().map(|s| s.1).collect();
    assert_eq!(spoken, ["Il est 9 h 30.", "Bonne journée."]);
    assert_eq!(s.voice.ended(), vec![first.clone()]);

    // A follow-up, without the wake word: Jarvis just spoke.
    let second = request(&mut s, "Et à Tokyo ?").await;
    let mut seen = until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnDelta { .. })
    })
    .await;
    seen.extend(sounds(&mut s, &second).await);

    // The user speaks over the answer: the turn ends within 200 ms.
    let cut = Instant::now();
    s.voice.emit(VoiceEvent::BargeIn);
    seen.extend(until_ended(&mut s.events, &second).await);
    let elapsed = cut.elapsed();
    assert!(elapsed < INTERRUPTION, "{elapsed:?}");
    assert!(matches!(
        seen.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
    all_of_turn(&seen, &second);
    // The voice was stopped, and the conversation still listens.
    assert!(s.voice.stops() >= 1);
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    assert_eq!(s.orchestrator.session().turns.len(), 2);
}
