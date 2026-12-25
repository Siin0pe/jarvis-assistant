//! The sentence the voice reads, placed in the answer (`speech.sentence`):
//! each `tts.sentence` gives where its sentence ends in the text of the
//! turn's deltas, and a voice that refuses a sentence lets the rest of the
//! answer show as it comes.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;
#[path = "support/time.rs"]
mod time;

use fakes::{FakeTools, says};
use jarvis_protocol::{
    Command, CommandOutcome, Event, EventEnvelope, Lang, ListenState, TurnId, VoiceEvent,
    VoiceHealth,
};
use support::{ask, next, setup, spoken_turn, until, until_ended, wake};
use time::after;
use tokio::sync::broadcast;

/// The answer: « Bonjour. Il fait 20 °C à Paris. À bientôt. », 42 UTF-16
/// code units, in three deltas.
const DELTAS: [&str; 3] = ["Bonjour. ", "Il fait 20 °C à Paris. ", "À bientôt."];

/// Emits the voice's `tts.sentence` for sentence `index` of `turn_id`, and
/// returns the next `speech.sentence`.
async fn sentence(
    voice: &jarvis_protocol::mock::MockVoiceLink,
    events: &mut broadcast::Receiver<EventEnvelope>,
    turn_id: &TurnId,
    index: u32,
) -> EventEnvelope {
    voice.emit(VoiceEvent::TtsSentence {
        turn_id: turn_id.clone(),
        index,
    });
    until(events, |envelope| {
        matches!(envelope.event, Event::SpeechSentence { .. })
    })
    .await
    .pop()
    .unwrap()
}

#[tokio::test]
async fn each_sentence_heard_gives_where_it_ends_in_the_answer() {
    let mut s = setup(vec![says(&DELTAS)], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    let turn_id = s.orchestrator.submit(ask("salut")).await.unwrap();
    until_ended(&mut s.events, &turn_id).await;
    assert_eq!(s.voice.spoken().len(), 3);

    // « Bonjour. » ends at 8, « … Paris. » at 31, « À bientôt. » at 42.
    for (index, end) in [(0, 8), (1, 31), (2, 42)] {
        let heard = sentence(&s.voice, &mut s.events, &turn_id, index).await;
        assert_eq!(heard.event, Event::SpeechSentence { end: Some(end) });
        assert_eq!(heard.turn_id.as_ref(), Some(&turn_id));
    }
}

#[tokio::test]
async fn a_voice_that_refuses_a_sentence_lets_the_answer_show_as_it_comes() {
    let mut s = setup(vec![says(&DELTAS)], FakeTools::new(&[]), true);
    s.voice.refuse_speech();
    let turn_id = s.orchestrator.submit(ask("salut")).await.unwrap();
    let events = until_ended(&mut s.events, &turn_id).await;
    let released: Vec<&EventEnvelope> = events
        .iter()
        .filter(|envelope| matches!(envelope.event, Event::SpeechSentence { .. }))
        .collect();
    assert_eq!(released.len(), 1, "{events:#?}");
    assert_eq!(released[0].event, Event::SpeechSentence { end: None });
    assert_eq!(released[0].turn_id.as_ref(), Some(&turn_id));
}

#[tokio::test]
async fn an_answer_with_nothing_to_read_shows_whole() {
    let mut s = setup(vec![says(&["---"])], FakeTools::new(&[]), true);
    let turn_id = s.orchestrator.submit(ask("salut")).await.unwrap();
    let events = until_ended(&mut s.events, &turn_id).await;
    assert_eq!(s.voice.spoken(), Vec::new());
    let released: Vec<&EventEnvelope> = events
        .iter()
        .filter(|envelope| matches!(envelope.event, Event::SpeechSentence { .. }))
        .collect();
    assert_eq!(released.len(), 1, "{events:#?}");
    assert_eq!(released[0].event, Event::SpeechSentence { end: None });
}

#[tokio::test]
async fn an_answer_shown_without_voice_sends_no_sentence() {
    let mut s = setup(vec![says(&DELTAS)], FakeTools::new(&[]), false);
    let turn_id = s.orchestrator.submit(ask("salut")).await.unwrap();
    let events = until_ended(&mut s.events, &turn_id).await;
    assert!(
        !events
            .iter()
            .any(|envelope| matches!(envelope.event, Event::SpeechSentence { .. })),
        "{events:#?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_silent_turn_releases_the_answer_without_speaking_or_opening_a_window() {
    let mut s = setup(vec![says(&DELTAS)], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let turn_id = spoken_turn(&mut s, "salut", Lang::Fr).await;
    // Halfway through the 20 s follow-up window opened by `turn.ended`.
    after(10_000).await;
    s.voice.emit(VoiceEvent::TtsSilent {
        turn_id: turn_id.clone(),
    });
    let released = next(&mut s.events).await;
    assert_eq!(released.event, Event::SpeechSentence { end: None });
    assert_eq!(released.turn_id.as_ref(), Some(&turn_id));
    // 1 ms past the original 20 s window: no `speech.state` came, and
    // `tts.silent` opened no new window.
    after(10_001).await;
    let rest = next(&mut s.events).await;
    assert_eq!(
        rest.event,
        Event::ListenState {
            state: ListenState::Idle
        }
    );
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);
}

#[tokio::test(start_paused = true)]
async fn a_silent_voice_test_sends_nothing() {
    let mut s = setup(vec![], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    let tested = s
        .orchestrator
        .try_handle(Command::VoiceTest { lang: Lang::Fr })
        .await;
    assert_eq!(tested, Ok(CommandOutcome::Accepted));
    let (test_id, _, _) = s.voice.spoken().pop().unwrap();
    s.voice.emit(VoiceEvent::TtsSilent { turn_id: test_id });
    s.voice.emit(VoiceEvent::Health {
        health: VoiceHealth::Ready,
    });
    assert_eq!(
        next(&mut s.events).await.event,
        Event::VoiceHealth {
            health: VoiceHealth::Ready
        }
    );
}
