//! What a follow-up window hears, on tokio's paused clock: in the window an
//! answer opened, a transcript from elsewhere in the room (a video, a
//! television) is neither heard nor counted, and the window keeps its end;
//! in the window a wake opened, every transcript is heard.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/time.rs"]
mod time;

use std::sync::Arc;

use jarvis_core::{EventBus, FollowUp, ListenController, ListenTimeouts, WakeSource};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{Event, EventEnvelope, ListenState};
use time::after;
use tokio::sync::broadcast;

struct Setup {
    listen: Arc<ListenController>,
    voice: Arc<MockVoiceLink>,
    events: broadcast::Receiver<EventEnvelope>,
}

/// Jarvis woken by the shortcut, its events read, then the request said
/// after the wake heard and answered: a follow-up window is open.
async fn answered() -> Setup {
    let voice = Arc::new(MockVoiceLink::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let listen = ListenController::new(voice.clone(), bus, ListenTimeouts::default());
    assert_eq!(listen.wake(WakeSource::Shortcut).await, ListenState::Active);
    while events.try_recv().is_ok() {}
    assert!(listen.hears_final(FollowUp::Answers).await);
    listen.on_turn_started().await;
    listen.on_turn_ended().await;
    Setup {
        listen,
        voice,
        events,
    }
}

/// The next event is `listen.state { idle }`, and the voice was told.
fn rested(s: &mut Setup) {
    assert_eq!(
        s.events.try_recv().unwrap().event,
        Event::ListenState {
            state: ListenState::Idle
        }
    );
    assert!(s.events.try_recv().is_err(), "nothing else, nothing said");
    assert_eq!(s.voice.listen_state(), ListenState::Idle);
}

#[tokio::test(start_paused = true)]
async fn a_transcript_from_elsewhere_is_neither_heard_nor_counted() {
    let mut s = answered().await;
    for _ in 0..5 {
        assert!(!s.listen.hears_final(FollowUp::Unrelated).await);
        assert!(!s.listen.hears_final(FollowUp::Flow).await);
    }
    assert!(s.listen.hears_requests());
    assert!(s.events.try_recv().is_err(), "no state changed");
    // The three replies without « Jarvis » are still to come: the third
    // closes the window, and its answer takes Jarvis back to rest.
    for reply in 1..=3 {
        assert!(
            s.listen.hears_final(FollowUp::Answers).await,
            "reply {reply}"
        );
        s.listen.on_turn_started().await;
        s.listen.on_turn_ended().await;
    }
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn a_window_that_hears_a_video_keeps_its_end() {
    let mut s = answered().await;
    after(10_000).await;
    assert!(!s.listen.hears_final(FollowUp::Unrelated).await);
    after(9_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn a_transcript_from_elsewhere_after_the_window_ended_takes_jarvis_back_to_rest() {
    let mut s = answered().await;
    // Speech starts in the window, which ends while it is said.
    after(19_000).await;
    s.listen.on_speech_start().await;
    after(2_000).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(!s.listen.hears_final(FollowUp::Flow).await);
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn in_the_window_a_wake_opened_every_transcript_is_heard() {
    let mut s = answered().await;
    // « Jarvis » again in the conversation: the request said with it is
    // heard whatever it says.
    s.listen.wake(WakeSource::WakeWord).await;
    while s.events.try_recv().is_ok() {}
    assert!(s.listen.hears_final(FollowUp::Unrelated).await);
}

#[tokio::test(start_paused = true)]
async fn a_transcript_with_no_word_is_never_a_request_and_keeps_the_window() {
    let mut s = answered().await;
    after(10_000).await;
    for _ in 0..5 {
        assert!(!s.listen.hears_final(FollowUp::Empty).await);
    }
    assert!(s.events.try_recv().is_err(), "no state changed");
    after(9_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn a_transcript_with_no_word_after_a_wake_is_no_request() {
    let voice = Arc::new(MockVoiceLink::default());
    let listen = ListenController::new(voice, EventBus::new(), ListenTimeouts::default());
    assert_eq!(listen.wake(WakeSource::WakeWord).await, ListenState::Active);
    assert!(!listen.hears_final(FollowUp::Empty).await);
    // The request said next is still heard.
    assert!(listen.hears_final(FollowUp::Answers).await);
}

#[tokio::test(start_paused = true)]
async fn a_transcript_with_no_word_after_the_window_ended_takes_jarvis_back_to_rest() {
    let mut s = answered().await;
    after(19_000).await;
    s.listen.on_speech_start().await;
    after(2_000).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(!s.listen.hears_final(FollowUp::Empty).await);
    rested(&mut s);
}
