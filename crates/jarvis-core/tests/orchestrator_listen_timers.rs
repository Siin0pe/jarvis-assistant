//! The listening timers through the orchestrator's voice events (JAR-107),
//! on tokio's paused clock: a transcript counts without the wake word only
//! inside a window (8 s after a wake, 20 s after Jarvis spoke) or when its
//! speech started in one; « merci » closes the window; a minute without an
//! exchange pauses the conversation (EF-28), whatever voice talks in the
//! room without a request (JAR-236); a voice test from the settings is no
//! answer and opens no window (JAR-171); a request to stop worded freely
//! pauses through the model's `listen.pause`, and what is said next opens
//! no turn (JAR-297); after three requests in a row without the wake word,
//! an answer opens no window (JAR-240).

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

use fakes::{FakeTools, calls, says};
use jarvis_protocol::{
    Command, CommandOutcome, Event, Lang, ListenState, TurnId, UserInput, VoiceEvent,
};
use support::{Setup, next, said, setup, until, until_ended, wake};
use time::after;

/// The next turn starts for `text`, then ends.
async fn turn_for(s: &mut Setup, text: &str) -> TurnId {
    // After a wake, its `listen.state` and `listen.woke` come first.
    let started = until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await
    .pop()
    .unwrap();
    assert_eq!(
        started.event,
        Event::TurnStarted {
            input: UserInput::Voice {
                text: text.into(),
                lang: Lang::Fr
            }
        }
    );
    let turn_id = started.turn_id.unwrap();
    until_ended(&mut s.events, &turn_id).await;
    turn_id
}

/// Two answers, the voice's events listened to, Jarvis woken.
async fn woken() -> (Setup, tokio::task::JoinHandle<()>) {
    let mut s = setup(
        vec![says(&["Un."]), says(&["Deux."])],
        FakeTools::new(&[]),
        true,
    );
    let listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    (s, listener)
}

#[tokio::test(start_paused = true)]
async fn speech_started_1_ms_before_the_window_closes_is_a_request() {
    let (mut s, _listener) = woken().await;
    after(7_999).await;
    s.voice.emit(VoiceEvent::SpeechStart);
    after(2_000).await;
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    turn_for(&mut s, "Quelle heure est-il ?").await;
}

#[tokio::test(start_paused = true)]
async fn after_the_window_a_transcript_needs_the_wake_word() {
    let (mut s, _listener) = woken().await;
    after(8_001).await;
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice.emit(said("Et le dîner ?", Lang::Fr));
    // Still in the conversation: the wake word publishes no new state, and
    // the next turn is the request said after it.
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    turn_for(&mut s, "Quelle heure est-il ?").await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    assert_eq!(s.model.requests().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn after_jarvis_spoke_the_follow_up_window_lasts_20_s() {
    let (mut s, _listener) = woken().await;
    s.voice.emit(said("Compte avec moi.", Lang::Fr));
    let turn_id = turn_for(&mut s, "Compte avec moi.").await;
    after(10_000).await;
    s.voice.emit(VoiceEvent::TtsEnded { turn_id });
    assert_eq!(
        next(&mut s.events).await.event,
        Event::SpeechState { speaking: false }
    );
    after(19_999).await;
    s.voice.emit(said("Continue.", Lang::Fr));
    turn_for(&mut s, "Continue.").await;
}

#[tokio::test(start_paused = true)]
async fn thanks_closes_the_window_and_never_reaches_the_model() {
    let (mut s, _listener) = woken().await;
    s.voice.emit(said("Merci.", Lang::Fr));
    s.voice.emit(said("Et le dîner ?", Lang::Fr));
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    turn_for(&mut s, "Quelle heure est-il ?").await;
    assert_eq!(s.model.requests().len(), 1);
    assert_eq!(s.orchestrator.session().turns.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_minute_after_the_last_answer_the_conversation_pauses() {
    let (mut s, _listener) = woken().await;
    after(30_000).await;
    // Typed: no wake re-arms the minute, only the turn does.
    let turn_id = s
        .orchestrator
        .submit(support::ask("Compte avec moi."))
        .await;
    until_ended(&mut s.events, &turn_id).await;
    let conversation = s.orchestrator.session().id;
    after(59_999).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    after(2).await;
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ListenState {
            state: ListenState::Paused
        }
    );
    assert_eq!(s.voice.listen_state(), ListenState::Paused);
    // A pause keeps the conversation (EF-26).
    assert_eq!(s.orchestrator.session().id, conversation);
}

#[tokio::test(start_paused = true)]
async fn an_answer_only_shown_opens_the_follow_up_window() {
    let mut s = setup(
        vec![says(&["Un."]), says(&["Deux."])],
        FakeTools::new(&[]),
        false,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    after(10_000).await;
    let turn_id = s
        .orchestrator
        .submit(support::ask("Compte avec moi."))
        .await;
    until_ended(&mut s.events, &turn_id).await;
    after(19_999).await;
    s.voice.emit(said("Continue.", Lang::Fr));
    turn_for(&mut s, "Continue.").await;
}

#[tokio::test(start_paused = true)]
async fn a_voice_test_opens_no_follow_up_window() {
    let (mut s, _listener) = woken().await;
    after(8_001).await;
    let tested = s
        .orchestrator
        .try_handle(Command::VoiceTest { lang: Lang::Fr })
        .await;
    assert_eq!(tested, Ok(CommandOutcome::Accepted));
    let (test_id, _, _) = s.voice.spoken().pop().unwrap();
    s.voice.emit(VoiceEvent::TtsStarted {
        turn_id: test_id.clone(),
    });
    s.voice.emit(VoiceEvent::TtsEnded { turn_id: test_id });
    for speaking in [true, false] {
        assert_eq!(
            next(&mut s.events).await.event,
            Event::SpeechState { speaking }
        );
    }
    // Said right after the test, without the wake word: not a request.
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice.emit(said("Elle est jolie.", Lang::Fr));
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    turn_for(&mut s, "Quelle heure est-il ?").await;
    assert_eq!(s.model.requests().len(), 1);
}

/// A test asked before the first one ended waits in the voice's queue.
/// However many are asked, the end of the oldest is still a test's: it
/// opens no follow-up window (JAR-225).
#[tokio::test(start_paused = true)]
async fn the_oldest_of_many_voice_tests_queued_opens_no_follow_up_window() {
    let (mut s, _listener) = woken().await;
    after(8_001).await;
    // Nine tests in a row: one more than a list of eight ids would hold,
    // so the oldest one's end must be recognised as a test's on its own.
    let mut oldest = None;
    for _ in 0..9 {
        let tested = s
            .orchestrator
            .try_handle(Command::VoiceTest { lang: Lang::Fr })
            .await;
        assert_eq!(tested, Ok(CommandOutcome::Accepted));
        let (test_id, _, _) = s.voice.spoken().pop().unwrap();
        oldest.get_or_insert(test_id);
    }
    let oldest = oldest.unwrap();
    s.voice.emit(VoiceEvent::TtsStarted {
        turn_id: oldest.clone(),
    });
    s.voice.emit(VoiceEvent::TtsEnded { turn_id: oldest });
    for speaking in [true, false] {
        assert_eq!(
            next(&mut s.events).await.event,
            Event::SpeechState { speaking }
        );
    }
    // Said right after it, without the wake word: not a request.
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice.emit(said("Elle est jolie.", Lang::Fr));
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    turn_for(&mut s, "Quelle heure est-il ?").await;
    assert_eq!(s.model.requests().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_voice_talking_in_the_room_does_not_hold_the_automatic_pause() {
    // JAR-236: a television after one « Jarvis ». Its speech starts inside
    // the window and after it, and its transcripts, out of the window, are
    // never requests: the conversation still pauses a minute after the wake.
    let (s, _listener) = woken().await;
    for at in (0..59_500).step_by(700) {
        s.voice.emit(VoiceEvent::SpeechStart);
        if at > 8_000 {
            s.voice.emit(said("Et voici la météo.", Lang::Fr));
        }
        after(700).await;
    }
    // 85 starts, 700 ms apart: the clock is at 59.5 s.
    s.voice.emit(VoiceEvent::SpeechStart);
    after(499).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    after(2).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Paused);
    assert_eq!(s.voice.listen_state(), ListenState::Paused);
    assert_eq!(s.model.requests().len(), 0);
    assert_eq!(s.orchestrator.session().turns.len(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_request_to_stop_in_any_words_pauses_and_what_is_said_next_opens_no_turn() {
    let mut s = setup(
        vec![
            calls(&[("listen.pause", "{}")]),
            says(&["D'accord, je me tais."]),
            says(&["Il est midi."]),
        ],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    // Said on the beta: too long for a direct command, so the model hears it.
    let stop =
        "Je t'ai dit d'arrêter, c'est-à-dire même si après je dis quelque chose, tu t'arrêtes.";
    s.voice.emit(said(stop, Lang::Fr));
    let turn_id = turn_for(&mut s, stop).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Paused);
    // The answer's end opens no follow-up window.
    s.voice.emit(VoiceEvent::TtsEnded { turn_id });
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice.emit(said("Va voir si tu réponds.", Lang::Fr));
    // « Jarvis » takes the conversation up again: the next turn is the
    // request said after it.
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    turn_for(&mut s, "Quelle heure est-il ?").await;
    assert_eq!(s.model.requests().len(), 3);
    assert_eq!(
        s.orchestrator.session().turns.len(),
        2,
        "the conversation is kept"
    );
}

/// One answer per item of `answers`, the voice's events listened to,
/// Jarvis woken.
async fn woken_for(answers: &[&str]) -> (Setup, tokio::task::JoinHandle<()>) {
    let answers = answers.iter().map(|answer| says(&[answer])).collect();
    let mut s = setup(answers, FakeTools::new(&[]), true);
    let listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    (s, listener)
}

#[tokio::test(start_paused = true)]
async fn a_television_answered_in_each_window_stops_after_three_turns_then_pauses() {
    // JAR-240: after one « Jarvis », a television talks in each follow-up
    // window. Each sentence was a request, each answer opened 20 s more,
    // and Jarvis answered it without end.
    let (mut s, _listener) = woken_for(&["Un.", "Deux.", "Trois.", "Quatre.", "Cinq."]).await;
    s.voice.emit(said("Allume la lumière.", Lang::Fr));
    turn_for(&mut s, "Allume la lumière.").await;
    for line in [
        "Et voici la météo.",
        "Il pleuvra demain.",
        "Restez avec nous.",
    ] {
        after(1_000).await;
        s.voice.emit(VoiceEvent::SpeechStart);
        s.voice.emit(said(line, Lang::Fr));
        turn_for(&mut s, line).await;
    }
    // The third request without « Jarvis » closed the window: the
    // television goes on talking, no turn starts.
    for _ in 0..29 {
        s.voice.emit(VoiceEvent::SpeechStart);
        s.voice.emit(said("Et maintenant, le sport.", Lang::Fr));
        after(2_000).await;
    }
    // 3 s of turns, then 29 sentences 2 s apart: the clock is at 61 s.
    assert_eq!(s.model.requests().len(), 4);
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    // A minute after the last answer, the conversation pauses (EF-28).
    after(2_001).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Paused);
    assert_eq!(s.model.requests().len(), 4);
    assert_eq!(s.orchestrator.session().turns.len(), 4);
}

#[tokio::test(start_paused = true)]
async fn a_wake_lets_jarvis_hear_three_requests_without_it_again() {
    let (mut s, _listener) = woken_for(&["1", "2", "3", "4", "5", "6"]).await;
    for line in ["Un.", "Deux.", "Trois.", "Quatre."] {
        s.voice.emit(said(line, Lang::Fr));
        turn_for(&mut s, line).await;
    }
    // The third request without « Jarvis » closed the window.
    s.voice.emit(said("Cinq ?", Lang::Fr));
    // « Jarvis » again: the request said with it is heard, and the count
    // starts again, so the next one without it is heard too.
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Cinq.", Lang::Fr));
    turn_for(&mut s, "Cinq.").await;
    s.voice.emit(said("Six.", Lang::Fr));
    turn_for(&mut s, "Six.").await;
    assert_eq!(s.model.requests().len(), 6);
}
