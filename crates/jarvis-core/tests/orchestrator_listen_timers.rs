//! The listening timers through the orchestrator's voice events,
//! on tokio's paused clock: a transcript counts without the wake word only
//! inside a window (8 s after a wake, 20 s after Jarvis spoke) or when its
//! speech started in one; the end of a window, « merci » and a minute
//! without an exchange take Jarvis back to rest, the conversation kept
//! (EF-28), whatever voice talks in the room without a request; a voice
//! test from the settings is no answer and opens no window; « arrête de
//! m'écouter » pauses, what is said next opens no turn, and the pause keeps
//! the conversation however long it lasts; after three requests in a row
//! without the wake word, the answer takes Jarvis back to rest; five
//! minutes without an exchange close the conversation (ADR-0083); a reply
//! with no cue in a follow-up window starts its turn, a flow of speech
//! none; a last request that starts nothing takes Jarvis back to rest.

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
    Command, CommandOutcome, Event, Lang, ListenState, TurnId, UserInput, VoiceEvent,
};
use support::{Setup, eventually, next, said, setup, until, until_ended, wake};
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
    // Back to rest at the end of the window: the wake word wakes Jarvis
    // again, and the next turn is the request said after it.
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
async fn a_minute_after_the_last_answer_jarvis_goes_back_to_rest() {
    let (mut s, _listener) = woken().await;
    s.voice.emit(said("Compte avec moi.", Lang::Fr));
    turn_for(&mut s, "Compte avec moi.").await;
    let conversation = s.orchestrator.session().id;
    let spoken = s.voice.spoken().len();
    // A noise in the window that never gives a transcript: the window's
    // end waits for it, the minute does not.
    after(19_999).await;
    s.voice.emit(VoiceEvent::SpeechStart);
    after(39_999).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    after(3).await;
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ListenState {
            state: ListenState::Idle
        }
    );
    assert_eq!(s.voice.listen_state(), ListenState::Idle);
    assert_eq!(s.voice.spoken().len(), spoken, "nothing is said");
    // The rest keeps the conversation.
    assert_eq!(s.orchestrator.session().id, conversation);
}

#[tokio::test(start_paused = true)]
async fn the_end_of_the_window_takes_jarvis_back_to_rest_in_the_same_conversation() {
    let (mut s, _listener) = woken().await;
    s.voice.emit(said("Compte avec moi.", Lang::Fr));
    turn_for(&mut s, "Compte avec moi.").await;
    let conversation = s.orchestrator.session().id;
    after(20_001).await;
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ListenState {
            state: ListenState::Idle
        }
    );
    assert_eq!(s.voice.listen_state(), ListenState::Idle);
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Continue.", Lang::Fr));
    turn_for(&mut s, "Continue.").await;
    assert_eq!(s.orchestrator.session().id, conversation);
    assert_eq!(s.orchestrator.session().turns.len(), 2);
}

#[tokio::test(start_paused = true)]
async fn five_minutes_without_an_exchange_close_the_conversation_and_the_next_wake_opens_a_new_one()
{
    let (mut s, _listener) = woken().await;
    s.voice.emit(said("Compte avec moi.", Lang::Fr));
    turn_for(&mut s, "Compte avec moi.").await;
    let conversation = s.orchestrator.session().id;
    after(299_000).await;
    assert_eq!(s.orchestrator.session().id, conversation);
    after(2_000).await;
    eventually(|| s.orchestrator.session().id != conversation).await;
    assert_eq!(
        s.orchestrator.session().turns,
        [] as [jarvis_protocol::Turn; 0]
    );
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Continue.", Lang::Fr));
    turn_for(&mut s, "Continue.").await;
    let session = s.orchestrator.session();
    assert_ne!(session.id, conversation);
    assert_eq!(session.turns.len(), 1);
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
    after(1_000).await;
    let turn_id = s
        .orchestrator
        .submit(support::ask("Compte avec moi."))
        .await
        .unwrap();
    until_ended(&mut s.events, &turn_id).await;
    after(19_999).await;
    s.voice.emit(said("Continue.", Lang::Fr));
    turn_for(&mut s, "Continue.").await;
}

#[tokio::test(start_paused = true)]
async fn a_voice_test_opens_no_follow_up_window() {
    let (mut s, _listener) = woken().await;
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
    // Said once the wake's window ended, without the wake word: not a
    // request, as the test opened no window.
    after(8_001).await;
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice.emit(said("Elle est jolie.", Lang::Fr));
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    turn_for(&mut s, "Quelle heure est-il ?").await;
    assert_eq!(s.model.requests().len(), 1);
}

/// A test asked before the first one ended waits in the voice's queue.
/// However many are asked, the end of the oldest is still a test's: it
/// opens no follow-up window.
#[tokio::test(start_paused = true)]
async fn the_oldest_of_many_voice_tests_queued_opens_no_follow_up_window() {
    let (mut s, _listener) = woken().await;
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
    // Said once the wake's window ended, without the wake word: not a
    // request, as the test opened no window.
    after(8_001).await;
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice.emit(said("Elle est jolie.", Lang::Fr));
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    turn_for(&mut s, "Quelle heure est-il ?").await;
    assert_eq!(s.model.requests().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_voice_talking_in_the_room_does_not_hold_the_return_to_rest() {
    // A television after one « Jarvis ». Its speech starts inside the
    // window and goes on, and none of its utterances gives a transcript:
    // the utterance started in the window is awaited 22 s past its end,
    // never longer, and what it says after is never a request.
    let (s, _listener) = woken().await;
    for _ in 0..42 {
        s.voice.emit(VoiceEvent::SpeechStart);
        after(700).await;
    }
    // 42 starts, 700 ms apart: the clock is at 29.4 s, the window ended
    // at 8 s.
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    for _ in 0..2 {
        s.voice.emit(VoiceEvent::SpeechStart);
        after(700).await;
    }
    s.voice.emit(said("Et voici la météo.", Lang::Fr));
    eventually(|| s.orchestrator.listen_state() == ListenState::Idle).await;
    assert_eq!(s.voice.listen_state(), ListenState::Idle);
    assert_eq!(s.model.requests().len(), 0);
    assert_eq!(s.orchestrator.session().turns.len(), 0);
}

#[tokio::test(start_paused = true)]
async fn stop_listening_to_me_pauses_and_the_pause_keeps_the_conversation() {
    let (mut s, _listener) = woken_for(&["Un.", "Il est midi."]).await;
    s.voice.emit(said("Compte avec moi.", Lang::Fr));
    turn_for(&mut s, "Compte avec moi.").await;
    let conversation = s.orchestrator.session().id;
    s.voice.emit(said("Arrête de m'écouter.", Lang::Fr));
    until(&mut s.events, |envelope| {
        envelope.event
            == Event::ListenState {
                state: ListenState::Paused,
            }
    })
    .await;
    assert_eq!(s.voice.listen_state(), ListenState::Paused);
    // Long past the conversation's end, what is said opens no turn.
    after(600_000).await;
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice.emit(said("Va voir si tu réponds.", Lang::Fr));
    assert_eq!(s.orchestrator.listen_state(), ListenState::Paused);
    // « Jarvis » takes the same conversation up again.
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    turn_for(&mut s, "Quelle heure est-il ?").await;
    assert_eq!(s.model.requests().len(), 2);
    assert_eq!(s.orchestrator.session().id, conversation);
    assert_eq!(s.orchestrator.session().turns.len(), 2);
}
#[tokio::test(start_paused = true)]
async fn after_a_pause_jarvis_said_alone_rests_then_hears_the_request_said_with_his_name() {
    let (mut s, _listener) = woken().await;
    assert_eq!(
        s.orchestrator.try_handle(Command::ListenPause).await,
        Ok(CommandOutcome::Accepted)
    );
    assert_eq!(s.orchestrator.listen_state(), ListenState::Paused);
    // « Jarvis » alone, then a clear pause: back to rest once the window
    // ends, never awake with requests dropped.
    s.voice.emit(VoiceEvent::Wake);
    eventually(|| s.orchestrator.listen_state() == ListenState::Active).await;
    after(8_001).await;
    eventually(|| s.orchestrator.listen_state() == ListenState::Idle).await;
    assert_eq!(s.voice.listen_state(), ListenState::Idle);
    // « Jarvis, quelle heure est-il ? »: a turn starts.
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    turn_for(&mut s, "Quelle heure est-il ?").await;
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
async fn a_television_answered_in_each_window_stops_after_three_turns_then_rests() {
    // After one « Jarvis », a television talks in each follow-up window:
    // Jarvis answers three of its sentences, then goes back to rest.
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
    // The third request without « Jarvis » closed the window, and its
    // answer took Jarvis back to rest: the television goes on talking, no
    // turn starts.
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);
    assert_eq!(s.voice.listen_state(), ListenState::Idle);
    for _ in 0..29 {
        s.voice.emit(VoiceEvent::SpeechStart);
        s.voice.emit(said("Et maintenant, le sport.", Lang::Fr));
        after(2_000).await;
    }
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);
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

#[tokio::test(start_paused = true)]
async fn a_reply_with_no_cue_in_the_follow_up_window_starts_its_turn() {
    let (mut s, _listener) = woken_for(&[
        "Demain à Lyon, il fera 12 degrés avec de la pluie.",
        "Canberra.",
    ])
    .await;
    s.voice
        .emit(said("Quel temps fera-t-il demain à Lyon ?", Lang::Fr));
    turn_for(&mut s, "Quel temps fera-t-il demain à Lyon ?").await;
    after(1_000).await;
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice
        .emit(said("C'est quoi la capitale de l'Australie ?", Lang::Fr));
    turn_for(&mut s, "C'est quoi la capitale de l'Australie ?").await;
    assert_eq!(s.model.requests().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_flow_of_speech_in_the_follow_up_window_starts_no_turn() {
    let (mut s, _listener) = woken_for(&["Voilà.", "C'est allumé."]).await;
    s.voice.emit(said("Allume la lumière.", Lang::Fr));
    turn_for(&mut s, "Allume la lumière.").await;
    after(1_000).await;
    s.voice.emit(VoiceEvent::SpeechStart);
    let flow = "Bonjour à tous et bienvenue dans cette nouvelle vidéo. ".repeat(4);
    s.voice.emit(said(&flow, Lang::Fr));
    // The next reply is heard: the first turn to start after the flow is
    // its own.
    s.voice.emit(said("Et la cuisine aussi.", Lang::Fr));
    turn_for(&mut s, "Et la cuisine aussi.").await;
    assert_eq!(s.model.requests().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_last_request_that_starts_nothing_takes_jarvis_back_to_rest() {
    let (mut s, _listener) = woken_for(&["1", "2", "3"]).await;
    for line in ["Un.", "Deux.", "Trois."] {
        s.voice.emit(said(line, Lang::Fr));
        turn_for(&mut s, line).await;
    }
    // The third request without « Jarvis » is a « stop » read once Jarvis
    // is silent: it closes the window and starts nothing.
    s.voice.emit(said("Stop.", Lang::Fr));
    after(10).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);
    assert_eq!(s.voice.listen_state(), ListenState::Idle);
    assert_eq!(s.model.requests().len(), 3);
}
