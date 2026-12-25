//! The push-to-talk key over what else happens (ADR-0124): a request said
//! over an answer, an answer that ends while the key is held, a hold longer
//! than any window, and a tap that says nothing.

#![expect(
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

use fakes::{Answer, FakeTools, says, text};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{
    Command, CommandOutcome, CoreSettings, Event, Lang, ListenState, VoiceEvent,
};
use support::{Setup, ask, eventually, next, said, spoken_turn, until_ended};

/// Jarvis with `answers`, in push to talk or not, his voice listened to.
async fn jarvis(answers: Vec<Answer>, push_to_talk: bool) -> Setup {
    let mut config = support::config(true);
    config.settings.push_to_talk = push_to_talk;
    let voice = Arc::new(MockVoiceLink::default());
    let mut s = support::setup_config(answers, FakeTools::new(&[]), config, voice);
    s.orchestrator.follow_microphone().await;
    while s.events.try_recv().is_ok() {}
    s.orchestrator.listen().expect("the first listener");
    s
}

async fn key(s: &Setup, pressed: bool) {
    let outcome = s
        .orchestrator
        .try_handle(Command::VoicePtt { pressed })
        .await;
    assert_eq!(outcome, Ok(CommandOutcome::Accepted));
}

/// An answer that never ends by itself, as far as its first words.
async fn answering(s: &mut Setup) -> jarvis_protocol::TurnId {
    let turn = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    turn
}

fn hangs() -> Answer {
    Answer::Hang(text(&["Le mail parle de"]))
}

#[tokio::test]
async fn a_request_said_over_an_answer_is_heard() {
    for push_to_talk in [true, false] {
        let mut s = jarvis(vec![hangs(), says(&["Il est 9 h 30."])], push_to_talk).await;
        let turn = answering(&mut s).await;
        key(&s, true).await;
        s.voice.emit(VoiceEvent::SpeechStart);
        s.voice.emit(VoiceEvent::BargeIn);
        until_ended(&mut s.events, &turn).await;
        assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
        key(&s, false).await;
        spoken_turn(&mut s, "Quelle heure est-il ?", Lang::Fr).await;
        assert_eq!(s.orchestrator.session().turns.len(), 2, "{push_to_talk}");
    }
}

#[tokio::test]
async fn an_answer_that_ends_leaves_the_key_its_listening() {
    // Ended while the key is held, or between its release and the
    // transcript.
    for released_first in [false, true] {
        let mut s = jarvis(vec![hangs(), says(&["Il est 9 h 30."])], true).await;
        let turn = answering(&mut s).await;
        key(&s, true).await;
        s.voice.emit(VoiceEvent::SpeechStart);
        tokio::task::yield_now().await;
        if released_first {
            key(&s, false).await;
        }
        s.orchestrator.interrupt(&turn).await.unwrap();
        until_ended(&mut s.events, &turn).await;
        assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
        if !released_first {
            key(&s, false).await;
        }
        spoken_turn(&mut s, "Quelle heure est-il ?", Lang::Fr).await;
        s.voice.emit(VoiceEvent::Released { press: 1 });
        assert_eq!(s.orchestrator.session().turns.len(), 2, "{released_first}");
        eventually(|| s.orchestrator.listen_state() == ListenState::Idle).await;
    }
}

/// The window of a key is never an answer's, where a text longer than any
/// reply is taken for a television: neither while the key is held, nor
/// between its release and the transcript.
#[tokio::test]
async fn a_long_request_dictated_past_an_answers_end_is_heard() {
    for released_first in [false, true] {
        let mut s = jarvis(vec![hangs(), says(&["C'est noté."])], false).await;
        let turn = answering(&mut s).await;
        key(&s, true).await;
        s.voice.emit(VoiceEvent::SpeechStart);
        tokio::task::yield_now().await;
        if released_first {
            key(&s, false).await;
        }
        s.orchestrator.interrupt(&turn).await.unwrap();
        until_ended(&mut s.events, &turn).await;
        if !released_first {
            key(&s, false).await;
        }
        spoken_turn(&mut s, &"le lait et le pain, ".repeat(15), Lang::Fr).await;
        assert_eq!(s.orchestrator.session().turns.len(), 2, "{released_first}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_key_held_listens_for_as_long_as_it_is() {
    for push_to_talk in [true, false] {
        let mut s = jarvis(vec![says(&["Il est 9 h 30."])], push_to_talk).await;
        key(&s, true).await;
        // Past the window, the automatic pause and the conversation's end.
        tokio::time::sleep(Duration::from_secs(600)).await;
        assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
        s.voice.emit(VoiceEvent::SpeechStart);
        tokio::task::yield_now().await;
        key(&s, false).await;
        while s.events.try_recv().is_ok() {}
        spoken_turn(&mut s, "Quelle heure est-il ?", Lang::Fr).await;
        assert_eq!(s.orchestrator.session().turns.len(), 1, "{push_to_talk}");
    }
}

/// Neither « merci », nor push to talk turned on, nor the bound on the
/// requests without « Jarvis » closes a listening the user holds open.
#[tokio::test]
async fn nothing_said_or_set_closes_the_listening_of_a_key_held() {
    let answers = std::iter::repeat_with(|| says(&["Oui."])).take(6).collect();
    let mut s = jarvis(answers, false).await;
    key(&s, true).await;
    let settings = Box::new(CoreSettings {
        push_to_talk: true,
        ..s.orchestrator.settings()
    });
    let update = Command::SettingsUpdate { settings };
    let outcome = s.orchestrator.try_handle(update).await;
    assert_eq!(outcome, Ok(CommandOutcome::Accepted));
    s.voice.emit(said("Merci.", Lang::Fr));
    for asked in 1..=6 {
        s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
        while !matches!(next(&mut s.events).await.event, Event::TurnEnded { .. }) {}
        assert_eq!(s.orchestrator.session().turns.len(), asked);
        assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    }
}

#[tokio::test(start_paused = true)]
async fn a_tap_without_speech_rests_once_the_voice_has_closed_the_microphone() {
    let s = jarvis(Vec::new(), true).await;
    key(&s, true).await;
    key(&s, false).await;
    // What was said in time may still come: only the voice knows.
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    let released = tokio::time::Instant::now();
    s.voice.emit(VoiceEvent::Released { press: 1 });
    eventually(|| s.orchestrator.listen_state() == ListenState::Idle).await;
    assert!(released.elapsed() < Duration::from_secs(1));
}

#[tokio::test(start_paused = true)]
async fn a_voice_that_never_answers_the_release_still_lets_jarvis_rest() {
    let s = jarvis(Vec::new(), true).await;
    key(&s, true).await;
    key(&s, false).await;
    tokio::time::sleep(Duration::from_secs(9)).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);
}

/// Nor does it take the follow-up window from an answer that ends later.
#[tokio::test(start_paused = true)]
async fn a_release_never_answered_leaves_a_later_answer_its_window() {
    let mut s = jarvis(vec![hangs(), says(&["Il est 9 h 30."])], false).await;
    let turn = answering(&mut s).await;
    key(&s, true).await;
    key(&s, false).await;
    // Past the key's window, during the turn.
    tokio::time::sleep(Duration::from_secs(9)).await;
    s.orchestrator.interrupt(&turn).await.unwrap();
    until_ended(&mut s.events, &turn).await;
    tokio::time::sleep(Duration::from_secs(12)).await;
    spoken_turn(&mut s, "Quelle heure est-il ?", Lang::Fr).await;
}

#[tokio::test]
async fn an_older_release_never_closes_a_key_pressed_again() {
    let mut s = jarvis(vec![says(&["Il est 9 h 30."])], true).await;
    key(&s, true).await;
    key(&s, false).await;
    key(&s, true).await;
    s.voice.emit(VoiceEvent::Released { press: 1 });
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    while !matches!(next(&mut s.events).await.event, Event::TurnStarted { .. }) {}
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
}

/// Two requests said one after the other while the voice still reads the
/// first: its release comes once the second key is up too.
#[tokio::test]
async fn an_older_release_never_drops_the_request_of_a_newer_press() {
    let answers = vec![says(&["Il est 9 h 30."]), says(&["Il fait beau."])];
    let mut s = jarvis(answers, true).await;
    for _ in 0..2 {
        key(&s, true).await;
        key(&s, false).await;
    }
    while s.events.try_recv().is_ok() {}
    spoken_turn(&mut s, "Quelle heure est-il ?", Lang::Fr).await;
    s.voice.emit(VoiceEvent::Released { press: 1 });
    s.voice.emit(VoiceEvent::SpeechStart);
    spoken_turn(&mut s, "Et la météo ?", Lang::Fr).await;
    s.voice.emit(VoiceEvent::Released { press: 2 });
    eventually(|| s.orchestrator.listen_state() == ListenState::Idle).await;
    assert_eq!(s.orchestrator.session().turns.len(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_tap_when_the_microphone_listens_by_itself_leaves_the_window_open() {
    let s = jarvis(Vec::new(), false).await;
    key(&s, true).await;
    key(&s, false).await;
    s.voice.emit(VoiceEvent::Released { press: 1 });
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
}
