//! The end of a listening window, on tokio's paused clock: « Jarvis »
//! said alone awaits no transcript (the wake word is read from it,
//! ADR-0080), and an utterance started in the window that gives none (a
//! cough, a breath, Jarvis's echo) still ends in rest. An utterance that
//! goes on after a pause once the window ended, or that a shortcut caught
//! under way, is heard. Awake, Jarvis never drops a request while showing
//! that he listens.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::said;
use crate::support::time;

use std::sync::Arc;

use jarvis_core::{Cue, EventBus, FollowUp, ListenController, ListenTimeouts, WakeSource};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{Event, EventEnvelope, ListenState, TurnId};
use said::said;
use time::after;
use tokio::sync::broadcast;

struct Setup {
    listen: Arc<ListenController>,
    voice: Arc<MockVoiceLink>,
    events: broadcast::Receiver<EventEnvelope>,
}

fn setup() -> Setup {
    let voice = Arc::new(MockVoiceLink::default());
    let bus = EventBus::new();
    let events = bus.subscribe();
    let listen = ListenController::new(voice.clone(), bus, ListenTimeouts::default());
    Setup {
        listen,
        voice,
        events,
    }
}

/// Wakes Jarvis by his name and reads the `listen.state` and `listen.woke`
/// it publishes.
async fn woken(s: &mut Setup) {
    assert_eq!(
        s.listen.wake(WakeSource::WakeWord).await,
        ListenState::Active
    );
    assert_eq!(
        s.events.try_recv().unwrap().event,
        Event::ListenState {
            state: ListenState::Active
        }
    );
    assert_eq!(
        s.events.try_recv().unwrap().event,
        Event::ListenWoke {
            source: WakeSource::WakeWord
        }
    );
}

/// The next event is `listen.state { idle }`, and the voice was told.
fn rested(s: &mut Setup) {
    assert_eq!(
        s.events.try_recv().unwrap().event,
        Event::ListenState {
            state: ListenState::Idle
        }
    );
    assert!(s.events.try_recv().is_err(), "nothing else");
    assert_eq!(s.voice.listen_state(), ListenState::Idle);
    assert_eq!(s.listen.state(), ListenState::Idle);
}

#[tokio::test(start_paused = true)]
async fn jarvis_said_alone_listens_8_s_then_goes_back_to_rest() {
    let mut s = setup();
    assert!(!s.listen.hears_requests());
    // « Jarvis » alone: `voice.wake` with no `voice.final` after it.
    woken(&mut s).await;
    after(7_999).await;
    assert!(s.listen.hears_requests());
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
    assert!(
        !s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn the_request_said_with_the_name_is_heard() {
    let mut s = setup();
    // « Jarvis, quelle heure est-il ? »: `voice.wake`, then its request.
    woken(&mut s).await;
    assert!(
        s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
    assert_eq!(s.listen.state(), ListenState::Active);
}

#[tokio::test(start_paused = true)]
async fn jarvis_called_again_alone_in_a_window_awaits_no_transcript() {
    let mut s = setup();
    woken(&mut s).await;
    after(3_000).await;
    // « Jarvis » alone, said inside the window: its speech started there,
    // and its `voice.wake` ends it.
    s.listen.on_speech_start().await;
    s.listen.wake(WakeSource::WakeWord).await;
    assert_eq!(
        s.events.try_recv().unwrap().event,
        Event::ListenWoke {
            source: WakeSource::WakeWord
        }
    );
    after(7_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn speech_in_the_window_without_a_transcript_ends_in_rest() {
    // A cough, a breath or Jarvis's echo: speech starts in the window, and
    // the voice drops the utterance without a `voice.final`.
    let mut s = setup();
    woken(&mut s).await;
    after(7_000).await;
    s.listen.on_speech_start().await;
    after(1_001).await;
    assert!(!s.listen.hears_requests());
    assert_eq!(s.listen.state(), ListenState::Active);
    after(21_998).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn a_sentence_that_goes_on_after_a_pause_past_the_window_is_heard() {
    let mut s = setup();
    woken(&mut s).await;
    after(7_000).await;
    s.listen.on_speech_start().await;
    after(2_000).await;
    // The window ended during the sentence; the user pauses, then goes on:
    // the detector starts again inside the same utterance.
    s.listen.on_speech_start().await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.events.try_recv().is_err(), "no state changed");
    assert!(
        s.listen
            .hears_final(said(FollowUp::Answers(Cue::None)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn speech_that_goes_on_past_the_window_ends_in_rest_without_a_transcript() {
    let mut s = setup();
    woken(&mut s).await;
    after(7_000).await;
    s.listen.on_speech_start().await;
    // The window ends at 8 s.
    after(1_000).await;
    // Starts again and again: the wait keeps its end, 22 s after the
    // window's, at 30 s.
    for _ in 0..10 {
        s.listen.on_speech_start().await;
        after(2_000).await;
    }
    after(1_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
}

/// Jarvis woken by his name, a request heard, its answer spoken while the
/// user starts a sentence past the window: an utterance under way that no
/// window hears yet.
async fn speaking_over_the_answer(s: &mut Setup) {
    woken(s).await;
    assert!(
        s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
    let turn = TurnId::new("t1");
    s.listen.on_turn_started(turn.clone()).await;
    s.listen.on_tts_started().await;
    s.listen.on_turn_ended(&turn).await;
    after(21_000).await;
    s.listen.on_speech_start().await;
    s.listen.on_answer_spoken().await;
}

#[tokio::test(start_paused = true)]
async fn a_shortcut_pressed_during_a_sentence_hears_it_past_its_window() {
    let mut s = setup();
    speaking_over_the_answer(&mut s).await;
    s.listen.wake(WakeSource::Shortcut).await;
    while s.events.try_recv().is_ok() {}
    // The 8 s window ends while the sentence is still said.
    after(8_001).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(
        s.listen
            .hears_final(said(FollowUp::Answers(Cue::None)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn a_shortcut_counts_no_utterance_that_started_too_long_ago() {
    let mut s = setup();
    woken(&mut s).await;
    assert!(
        s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
    // A long turn: speech starts past the window and gives no transcript.
    let turn = TurnId::new("t1");
    s.listen.on_turn_started(turn.clone()).await;
    after(9_000).await;
    s.listen.on_speech_start().await;
    // Longer ago than any utterance lasts when the shortcut comes.
    after(22_000).await;
    s.listen.on_turn_ended(&turn).await;
    s.listen.wake(WakeSource::Shortcut).await;
    while s.events.try_recv().is_ok() {}
    after(8_001).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn a_wake_over_jarvis_voice_keeps_him_listening() {
    let mut s = setup();
    woken(&mut s).await;
    // The request said with the name, then three without it: the last
    // closes the window, and its answer is being spoken.
    for i in 0..4 {
        assert!(
            s.listen
                .hears_final(said(FollowUp::Answers(Cue::Short)))
                .await
        );
        let turn = TurnId::new(format!("t{i}"));
        s.listen.on_turn_started(turn.clone()).await;
        s.listen.on_tts_started().await;
        s.listen.on_turn_ended(&turn).await;
    }
    // « Jarvis, … » over his voice: the barge-in cuts it, the wake comes,
    // then the voice's end of speech.
    s.listen.on_speech_start().await;
    s.listen.wake(WakeSource::WakeWord).await;
    s.listen.on_answer_spoken().await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.listen.hears_requests());
    assert!(
        s.listen
            .hears_final(said(FollowUp::Answers(Cue::None)))
            .await
    );
    assert_eq!(s.listen.state(), ListenState::Active);
}
