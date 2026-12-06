//! The listening timers (JAR-107), on tokio's paused clock: the window of
//! 8 s after a wake, the follow-up window of 20 s after Jarvis spoke, and
//! the automatic pause after 1 min without an exchange (EF-28). Each is
//! tested with speech or an exchange 1 ms before its deadline, never at the
//! very instant (two timers due at once wake in no set order).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use jarvis_core::{Clock, EventBus, ListenController, ListenTimeouts, WakeSource};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{Event, EventEnvelope, ListenState};
use tokio::sync::broadcast;

#[derive(Debug)]
struct FixedClock;

impl Clock for FixedClock {
    fn now_ms(&self) -> u64 {
        1_000
    }
}

struct Setup {
    listen: Arc<ListenController>,
    voice: Arc<MockVoiceLink>,
    events: broadcast::Receiver<EventEnvelope>,
}

fn setup() -> Setup {
    let voice = Arc::new(MockVoiceLink::default());
    let bus = EventBus::new();
    let events = bus.subscribe();
    let listen = ListenController::new(
        voice.clone(),
        bus,
        Arc::new(FixedClock),
        ListenTimeouts::default(),
    );
    Setup {
        listen,
        voice,
        events,
    }
}

/// Moves tokio's clock by `ms` and lets the timers' tasks run.
async fn after(ms: u64) {
    tokio::time::advance(Duration::from_millis(ms)).await;
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

/// Wakes Jarvis and reads the `listen.state` it publishes.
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
}

#[tokio::test(start_paused = true)]
async fn after_a_wake_jarvis_listens_8_s_without_the_wake_word() {
    let mut s = setup();
    assert!(!s.listen.hears_requests());
    woken(&mut s).await;
    after(7_999).await;
    assert!(s.listen.hears_requests());
    after(2).await;
    // The window closed, the conversation did not (JAR-15).
    assert!(!s.listen.hears_requests());
    assert!(!s.listen.hears_final());
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.events.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn speech_started_1_ms_before_the_window_closes_is_heard() {
    let mut s = setup();
    woken(&mut s).await;
    after(7_999).await;
    s.listen.on_speech_start();
    // The transcript comes once the window closed.
    after(3_000).await;
    assert!(!s.listen.hears_requests());
    assert!(s.listen.hears_final());
    // Only that utterance: the next one needs the wake word.
    assert!(!s.listen.hears_final());
}

#[tokio::test(start_paused = true)]
async fn speech_started_after_the_window_is_someone_else() {
    let mut s = setup();
    woken(&mut s).await;
    after(8_001).await;
    s.listen.on_speech_start();
    after(1_000).await;
    assert!(!s.listen.hears_final());
}

#[tokio::test(start_paused = true)]
async fn a_new_wake_opens_a_new_window() {
    let mut s = setup();
    woken(&mut s).await;
    after(6_000).await;
    // Already active: nothing published, but the 8 s start again.
    assert_eq!(
        s.listen.wake(WakeSource::Shortcut).await,
        ListenState::Active
    );
    assert!(s.events.try_recv().is_err());
    after(7_999).await;
    assert!(s.listen.hears_requests());
    after(2).await;
    assert!(!s.listen.hears_requests());
}

#[tokio::test(start_paused = true)]
async fn after_jarvis_spoke_it_listens_20_s_without_the_wake_word() {
    let mut s = setup();
    woken(&mut s).await;
    after(10_000).await;
    assert!(!s.listen.hears_requests());
    s.listen.on_answer_spoken();
    after(19_999).await;
    assert!(s.listen.hears_requests());
    s.listen.on_speech_start();
    after(2).await;
    assert!(!s.listen.hears_requests());
    // Said 1 ms before the follow-up window closed: heard.
    assert!(s.listen.hears_final());
}

#[tokio::test(start_paused = true)]
async fn out_of_a_conversation_nothing_opens_a_window() {
    let s = setup();
    s.listen.on_answer_spoken();
    s.listen.on_speech_start();
    assert!(!s.listen.hears_requests());
    assert!(!s.listen.hears_final());
    after(120_000).await;
    assert_eq!(s.listen.state(), ListenState::Idle);
}

#[tokio::test(start_paused = true)]
async fn thanks_closes_the_window_and_keeps_the_conversation() {
    let mut s = setup();
    woken(&mut s).await;
    s.listen.on_answer_spoken();
    s.listen.close_window();
    assert!(!s.listen.hears_requests());
    assert!(!s.listen.hears_final());
    assert_eq!(s.listen.state(), ListenState::Active);
}

/// The next event is `listen.state { paused }`, and the voice was told.
fn paused(s: &mut Setup) {
    assert_eq!(
        s.events.try_recv().unwrap().event,
        Event::ListenState {
            state: ListenState::Paused
        }
    );
    assert_eq!(s.voice.listen_state(), ListenState::Paused);
    assert_eq!(s.listen.state(), ListenState::Paused);
}

#[tokio::test(start_paused = true)]
async fn a_minute_without_an_exchange_pauses_the_conversation() {
    let mut s = setup();
    woken(&mut s).await;
    after(59_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.events.try_recv().is_err());
    after(2).await;
    paused(&mut s);
    // Once paused, nothing more.
    after(120_000).await;
    assert!(s.events.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn an_exchange_1_ms_before_the_pause_restarts_the_minute() {
    let mut s = setup();
    woken(&mut s).await;
    after(59_999).await;
    s.listen.on_activity();
    after(59_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.events.try_recv().is_err());
    after(2).await;
    paused(&mut s);
}

#[tokio::test(start_paused = true)]
async fn an_answer_spoken_1_ms_before_the_pause_restarts_the_minute() {
    let mut s = setup();
    woken(&mut s).await;
    after(59_999).await;
    s.listen.on_answer_spoken();
    after(59_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    paused(&mut s);
}

#[tokio::test(start_paused = true)]
async fn speech_in_a_window_1_ms_before_the_pause_keeps_the_conversation() {
    let mut s = setup();
    woken(&mut s).await;
    // A follow-up window that ends with the minute: speech starts 1 ms
    // before both.
    after(40_000).await;
    s.listen.on_answer_spoken();
    after(19_999).await;
    s.listen.on_speech_start();
    after(2).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    // Its transcript, however late, is a request.
    after(20_000).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.listen.hears_final());
    assert!(s.events.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn speech_outside_a_window_does_not_delay_the_pause() {
    let mut s = setup();
    woken(&mut s).await;
    after(59_999).await;
    // Someone talks in the room, the window long closed.
    s.listen.on_speech_start();
    after(2).await;
    paused(&mut s);
}

#[tokio::test(start_paused = true)]
async fn a_pause_or_a_stop_clears_the_timers() {
    let mut s = setup();
    woken(&mut s).await;
    s.listen.pause().await;
    paused(&mut s);
    assert!(!s.listen.hears_requests());
    after(120_000).await;
    assert!(s.events.try_recv().is_err());

    // Resumed: a new window and a new minute, from the wake.
    woken(&mut s).await;
    assert!(s.listen.hears_requests());
    s.listen.stop().await;
    s.events.try_recv().unwrap();
    assert!(!s.listen.hears_requests());
    after(120_000).await;
    assert!(s.events.try_recv().is_err());
    assert_eq!(s.listen.state(), ListenState::Idle);
}

#[tokio::test(start_paused = true)]
async fn a_dropped_controller_leaves_no_timer_behind() {
    let mut s = setup();
    woken(&mut s).await;
    let weak = Arc::downgrade(&s.listen);
    drop(s.listen);
    assert!(weak.upgrade().is_none());
    after(120_000).await;
    assert!(s.events.try_recv().is_err());
}
