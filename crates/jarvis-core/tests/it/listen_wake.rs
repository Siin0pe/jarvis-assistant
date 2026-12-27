//! A wake while Jarvis listens, on tokio's paused clock: it opens the
//! window again, and no timer due at the same instant, no speech start and
//! no transcript that comes with it takes him back to rest. The voice sends
//! a call heard during a conversation as `voice.wake` then `voice.final`,
//! one after the other.

use crate::support::said;
use crate::support::time;

use std::sync::Arc;
use std::time::Duration;

use jarvis_core::{Cue, EventBus, FollowUp, ListenController, ListenTimeouts, WakeSource};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{Event, EventEnvelope, ListenState, TurnId};
use said::said;
use time::after;
use tokio::sync::broadcast;

struct Setup {
    listen: Arc<ListenController>,
    events: broadcast::Receiver<EventEnvelope>,
}

fn listening() -> Setup {
    let voice = Arc::new(MockVoiceLink::default());
    let bus = EventBus::new();
    let events = bus.subscribe();
    let listen = ListenController::new(voice, bus, ListenTimeouts::default());
    Setup { listen, events }
}

/// Whether Jarvis went back to rest since the last call.
fn rested(s: &mut Setup) -> bool {
    let mut rested = false;
    while let Ok(envelope) = s.events.try_recv() {
        rested |= envelope.event
            == Event::ListenState {
                state: ListenState::Idle,
            };
    }
    rested
}

/// Moves the clock by `ms` and wakes Jarvis by his name at that instant,
/// before the timers due then have run.
async fn wake_at(listen: &ListenController, ms: u64) {
    let ((), state) = tokio::join!(
        tokio::time::advance(Duration::from_millis(ms)),
        listen.wake(WakeSource::WakeWord),
    );
    assert_eq!(state, ListenState::Active);
    after(1).await;
}

/// Still awake, and a transcript is heard without the name.
async fn still_listening(s: &mut Setup) {
    assert!(!rested(s), "back to rest at the wake's instant");
    let listen = &s.listen;
    assert_eq!(listen.state(), ListenState::Active);
    assert!(listen.hears_requests());
    listen.on_speech_start().await;
    assert!(listen.hears_final(said(FollowUp::Answers(Cue::None))).await);
    assert_eq!(listen.state(), ListenState::Active);
}

#[tokio::test(start_paused = true)]
async fn a_wake_at_the_instant_the_window_ends_keeps_jarvis_listening() {
    let mut s = listening();
    let listen = Arc::clone(&s.listen);
    listen.wake(WakeSource::WakeWord).await;
    wake_at(&listen, 8_000).await;
    still_listening(&mut s).await;
}

#[tokio::test(start_paused = true)]
async fn a_wake_at_the_instant_the_wait_for_a_transcript_ends_keeps_jarvis_listening() {
    let mut s = listening();
    let listen = Arc::clone(&s.listen);
    listen.wake(WakeSource::WakeWord).await;
    after(7_000).await;
    listen.on_speech_start().await;
    after(1_000).await;
    // The window ended during the utterance: its transcript is awaited
    // 22 s.
    assert_eq!(listen.state(), ListenState::Active);
    wake_at(&listen, 22_000).await;
    still_listening(&mut s).await;
}

#[tokio::test(start_paused = true)]
async fn a_call_heard_with_its_request_during_a_conversation_is_heard() {
    let mut s = listening();
    let listen = Arc::clone(&s.listen);
    listen.wake(WakeSource::WakeWord).await;
    // Three requests without « Jarvis »: the last closes the window, and
    // Jarvis speaks its answer.
    for i in 0..4 {
        listen.on_speech_start().await;
        assert!(
            listen
                .hears_final(said(FollowUp::Answers(Cue::Short)))
                .await
        );
        let turn = TurnId::new(format!("t{i}"));
        listen.on_turn_started(turn.clone()).await;
        listen.on_tts_started().await;
        listen.on_turn_ended(&turn).await;
    }
    assert!(!listen.hears_requests());
    // « Jarvis, … » over his voice: the voice sends the wake, then the
    // transcript, the same millisecond.
    listen.on_speech_start().await;
    listen.wake(WakeSource::WakeWord).await;
    assert!(listen.hears_final(said(FollowUp::Flow)).await);
    listen.on_answer_spoken().await;
    after(1).await;
    assert_eq!(listen.state(), ListenState::Active);
    assert!(!rested(&mut s));
}
