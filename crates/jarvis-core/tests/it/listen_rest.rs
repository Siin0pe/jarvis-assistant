//! The return to rest and the conversation's end (ADR-0083), on tokio's
//! paused clock: the end of a window, « merci », a minute without an
//! exchange, and the answer to the third request
//! without « Jarvis », take Jarvis back to rest without a word, the
//! conversation kept; five minutes without an exchange end it; a pause
//! keeps it however long it lasts. Each deadline is tested 1 ms before and
//! after, never at the very instant.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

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
    voice: Arc<MockVoiceLink>,
    events: broadcast::Receiver<EventEnvelope>,
}

fn setup() -> Setup {
    setup_with(ListenTimeouts::default())
}

fn setup_with(timeouts: ListenTimeouts) -> Setup {
    let voice = Arc::new(MockVoiceLink::default());
    let bus = EventBus::new();
    let events = bus.subscribe();
    let listen = ListenController::new(voice.clone(), bus, timeouts);
    Setup {
        listen,
        voice,
        events,
    }
}

/// Wakes Jarvis and reads the `listen.state` and `listen.woke` it publishes.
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

/// Wakes Jarvis by the shortcut, which leaves no utterance under way, and
/// reads the `listen.state` and `listen.woke` it publishes.
async fn woken_by_the_shortcut(s: &mut Setup) {
    assert_eq!(
        s.listen.wake(WakeSource::Shortcut).await,
        ListenState::Active
    );
    let published: Vec<Event> = std::iter::from_fn(|| s.events.try_recv().ok())
        .map(|envelope| envelope.event)
        .collect();
    assert_eq!(
        published.last(),
        Some(&Event::ListenWoke {
            source: WakeSource::Shortcut
        })
    );
}

/// The next event is `listen.state { idle }`, and the voice was told:
/// Jarvis is back to waiting for his name, and says nothing.
fn rested(s: &mut Setup) {
    assert_eq!(
        s.events.try_recv().unwrap().event,
        Event::ListenState {
            state: ListenState::Idle
        }
    );
    assert!(s.events.try_recv().is_err(), "nothing else, nothing said");
    assert_eq!(s.voice.listen_state(), ListenState::Idle);
    assert_eq!(s.listen.state(), ListenState::Idle);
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
async fn the_end_of_a_window_takes_jarvis_back_to_rest_not_to_a_pause() {
    let mut s = setup();
    woken_by_the_shortcut(&mut s).await;
    after(7_999).await;
    assert!(s.listen.hears_requests());
    after(2).await;
    rested(&mut s);
    assert!(
        !s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn the_end_of_a_follow_up_window_takes_jarvis_back_to_rest() {
    let mut s = setup();
    woken_by_the_shortcut(&mut s).await;
    assert!(
        s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
    let turn = TurnId::new("t1");
    s.listen.on_turn_started(turn.clone()).await;
    s.listen.on_turn_ended(&turn).await;
    after(19_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn after_three_requests_without_the_name_the_answer_takes_jarvis_back_to_rest() {
    let mut s = setup();
    woken_by_the_shortcut(&mut s).await;
    // The request said after the wake, then three without « Jarvis ».
    for heard in 1..=4 {
        assert!(
            s.listen
                .hears_final(said(FollowUp::Answers(Cue::Short)))
                .await,
            "request {heard}"
        );
        let turn = TurnId::new(format!("t{heard}"));
        s.listen.on_turn_started(turn.clone()).await;
        s.listen.on_turn_ended(&turn).await;
        if heard < 4 {
            assert!(s.listen.hears_requests(), "request {heard}");
            assert!(s.events.try_recv().is_err(), "request {heard}");
        }
    }
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn the_third_request_without_the_name_rests_once_its_answer_is_spoken() {
    let mut s = setup();
    woken_by_the_shortcut(&mut s).await;
    for i in 1..=4 {
        assert!(
            s.listen
                .hears_final(said(FollowUp::Answers(Cue::Short)))
                .await
        );
        let turn = TurnId::new(format!("t{i}"));
        s.listen.on_turn_started(turn.clone()).await;
        s.listen.on_tts_started().await;
        s.listen.on_turn_ended(&turn).await;
        s.listen.on_answer_spoken().await;
    }
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn five_minutes_without_an_exchange_end_the_conversation() {
    let mut s = setup();
    woken_by_the_shortcut(&mut s).await;
    after(8_001).await;
    rested(&mut s);
    after(291_997).await;
    assert!(!s.listen.take_session_due());
    after(3).await;
    assert!(s.listen.take_session_due());
    // Told once, and taken once.
    assert!(
        tokio::time::timeout(Duration::ZERO, s.listen.session_ended())
            .await
            .is_ok()
    );
    assert!(!s.listen.take_session_due());
    // Already at rest: no state to publish.
    assert!(s.events.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn the_end_of_a_conversation_still_awake_stops_listening() {
    let mut s = setup_with(ListenTimeouts {
        idle: Duration::from_secs(600),
        follow_up: Duration::from_secs(600),
        auto_pause: Duration::from_secs(600),
        ..ListenTimeouts::default()
    });
    woken_by_the_shortcut(&mut s).await;
    s.listen.on_answer_spoken().await;
    after(300_001).await;
    rested(&mut s);
    assert!(s.listen.take_session_due());
}

#[tokio::test(start_paused = true)]
async fn a_wake_before_the_end_keeps_the_conversation() {
    let mut s = setup();
    woken_by_the_shortcut(&mut s).await;
    after(299_000).await;
    rested(&mut s);
    woken_by_the_shortcut(&mut s).await;
    after(2_000).await;
    assert!(!s.listen.take_session_due());
    // The five minutes count from the wake.
    after(297_999).await;
    assert!(!s.listen.take_session_due());
    after(2).await;
    assert!(s.listen.take_session_due());
}

#[tokio::test(start_paused = true)]
async fn a_pause_keeps_the_conversation_however_long_it_lasts() {
    let mut s = setup();
    woken_by_the_shortcut(&mut s).await;
    s.listen.pause().await;
    paused(&mut s);
    after(3_600_000).await;
    assert!(!s.listen.take_session_due());
    assert_eq!(s.listen.state(), ListenState::Paused);
    assert!(s.events.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn a_turn_holds_the_end_of_the_conversation_until_it_ends() {
    let mut s = setup();
    woken_by_the_shortcut(&mut s).await;
    let turn = TurnId::new("t1");
    s.listen.on_turn_started(turn.clone()).await;
    after(600_000).await;
    assert!(!s.listen.take_session_due());
    s.listen.on_turn_ended(&turn).await;
    after(299_999).await;
    assert!(!s.listen.take_session_due());
    after(2).await;
    assert!(s.listen.take_session_due());
}

#[tokio::test(start_paused = true)]
async fn thanks_takes_jarvis_back_to_rest_and_keeps_the_conversation() {
    let mut s = setup();
    woken(&mut s).await;
    s.listen.on_answer_spoken().await;
    s.listen.close_window().await;
    rested(&mut s);
    assert!(!s.listen.hears_requests());
    assert!(
        !s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
    assert!(!s.listen.take_session_due());
}

#[tokio::test(start_paused = true)]
async fn a_minute_without_an_exchange_takes_jarvis_back_to_rest() {
    // A window of 10 min, as the settings screen allows: only the minute
    // without an exchange ends it.
    let mut s = setup_with(ListenTimeouts {
        idle: Duration::from_secs(600),
        ..ListenTimeouts::default()
    });
    woken(&mut s).await;
    after(59_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.events.try_recv().is_err());
    after(2).await;
    rested(&mut s);
    // Once at rest, nothing more until the conversation's end.
    after(120_000).await;
    assert!(s.events.try_recv().is_err());
}
