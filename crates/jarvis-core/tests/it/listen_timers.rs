//! The listening timers, on tokio's paused clock: the window of 8 s after a
//! wake, the follow-up window of 20 s after Jarvis spoke, the return to rest
//! after 1 min without an exchange (EF-28), and the conversation's end after
//! 5 min. Each is tested with speech or an exchange 1 ms before its
//! deadline, never at the very instant (two timers due at once wake in no
//! set order).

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

/// Windows of 10 min, longer than the minute without an exchange, as the
/// settings screen allows: only that minute takes Jarvis back to rest.
fn setup_with_long_windows() -> Setup {
    setup_with(ListenTimeouts {
        idle: Duration::from_secs(600),
        follow_up: Duration::from_secs(600),
        ..ListenTimeouts::default()
    })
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

#[tokio::test(start_paused = true)]
async fn speech_started_1_ms_before_the_window_closes_is_heard() {
    let mut s = setup();
    woken(&mut s).await;
    after(7_999).await;
    s.listen.on_speech_start().await;
    // The transcript comes once the window closed.
    after(3_000).await;
    assert!(!s.listen.hears_requests());
    assert!(
        s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
    // Only that utterance: the next one needs the wake word.
    assert!(
        !s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn speech_started_after_the_window_is_someone_else() {
    let mut s = setup();
    woken(&mut s).await;
    after(8_001).await;
    s.listen.on_speech_start().await;
    after(1_000).await;
    assert!(
        !s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn a_new_wake_opens_a_new_window() {
    let mut s = setup();
    woken(&mut s).await;
    after(6_000).await;
    // Already active: no state published, only the wake, and the 8 s
    // start again.
    assert_eq!(
        s.listen.wake(WakeSource::Shortcut).await,
        ListenState::Active
    );
    assert_eq!(
        s.events.try_recv().unwrap().event,
        Event::ListenWoke {
            source: WakeSource::Shortcut
        }
    );
    assert!(s.events.try_recv().is_err());
    after(7_999).await;
    assert!(s.listen.hears_requests());
    after(2).await;
    assert!(!s.listen.hears_requests());
}

#[tokio::test(start_paused = true)]
async fn a_new_idle_timeout_applies_to_the_next_window() {
    let mut s = setup();
    s.listen.set_timeouts(ListenTimeouts {
        idle: Duration::from_secs(1),
        ..ListenTimeouts::default()
    });
    woken(&mut s).await;
    after(999).await;
    assert!(s.listen.hears_requests());
    after(2).await;
    assert!(!s.listen.hears_requests());
}

#[tokio::test(start_paused = true)]
async fn a_window_already_running_keeps_its_end() {
    let mut s = setup();
    woken(&mut s).await;
    // The settings change while the 8 s window runs: it keeps its end.
    s.listen.set_timeouts(ListenTimeouts {
        idle: Duration::from_secs(1),
        ..ListenTimeouts::default()
    });
    after(2_000).await;
    assert!(s.listen.hears_requests());
    after(5_999).await;
    assert!(s.listen.hears_requests(), "1 ms before its 8 s");
    after(2).await;
    assert!(!s.listen.hears_requests());
}

#[tokio::test(start_paused = true)]
async fn a_new_follow_up_timeout_applies_to_the_next_answer() {
    let mut s = setup();
    s.listen.set_timeouts(ListenTimeouts {
        follow_up: Duration::from_secs(2),
        ..ListenTimeouts::default()
    });
    woken(&mut s).await;
    after(7_000).await;
    s.listen.on_answer_spoken().await;
    after(1_999).await;
    assert!(s.listen.hears_requests());
    after(2).await;
    assert!(!s.listen.hears_requests());
}

#[tokio::test(start_paused = true)]
async fn pausing_twice_publishes_the_state_once() {
    let mut s = setup();
    woken(&mut s).await;
    s.listen.pause().await;
    paused(&mut s);
    // Already paused: the voice is not told again, no state is published.
    assert_eq!(s.listen.pause().await, ListenState::Paused);
    assert!(s.events.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn stopping_a_paused_conversation_closes_it() {
    let mut s = setup();
    woken(&mut s).await;
    s.listen.pause().await;
    paused(&mut s);

    assert_eq!(s.listen.stop().await, ListenState::Idle);
    assert_eq!(s.voice.listen_state(), ListenState::Idle);
    assert_eq!(
        s.events.try_recv().unwrap().event,
        Event::ListenState {
            state: ListenState::Idle
        }
    );
    // No timer fires once the conversation is closed.
    after(120_000).await;
    assert!(s.events.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn after_jarvis_spoke_it_listens_20_s_without_the_wake_word() {
    let mut s = setup();
    woken(&mut s).await;
    after(5_000).await;
    s.listen.on_answer_spoken().await;
    after(19_999).await;
    assert!(s.listen.hears_requests());
    s.listen.on_speech_start().await;
    after(2).await;
    assert!(!s.listen.hears_requests());
    // Said 1 ms before the follow-up window closed: heard.
    assert!(
        s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn out_of_a_conversation_nothing_opens_a_window() {
    let s = setup();
    s.listen.on_answer_spoken().await;
    s.listen.on_speech_start().await;
    assert!(!s.listen.hears_requests());
    assert!(
        !s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
    after(120_000).await;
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

#[tokio::test(start_paused = true)]
async fn an_exchange_1_ms_before_the_pause_restarts_the_minute() {
    // A card answered by voice, an answer said again: not a turn.
    let mut s = setup_with_long_windows();
    woken(&mut s).await;
    after(59_999).await;
    s.listen.on_activity().await;
    after(59_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.events.try_recv().is_err());
    after(2).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn a_turn_ended_1_ms_before_the_pause_restarts_the_minute() {
    let mut s = setup_with_long_windows();
    woken(&mut s).await;
    after(59_999).await;
    let turn = TurnId::new("t1");
    s.listen.on_turn_started(turn.clone()).await;
    s.listen.on_turn_ended(&turn).await;
    after(59_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.events.try_recv().is_err());
    after(2).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn an_answer_spoken_1_ms_before_the_pause_restarts_the_minute() {
    let mut s = setup_with_long_windows();
    woken(&mut s).await;
    after(59_999).await;
    s.listen.on_answer_spoken().await;
    after(59_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
}

/// Speech starts every 700 ms for `ms`, none of them a request: a
/// television in the room, or another voice.
async fn talking_in_the_room(s: &Setup, ms: u64) {
    for _ in 0..ms / 700 {
        s.listen.on_speech_start().await;
        after(700).await;
    }
    after(ms % 700).await;
}

#[tokio::test(start_paused = true)]
async fn speech_that_never_becomes_a_request_does_not_hold_the_pause() {
    // A voice talking without end inside a long window does not keep the
    // conversation from pausing.
    let mut s = setup_with_long_windows();
    woken(&mut s).await;
    talking_in_the_room(&s, 59_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.events.try_recv().is_err());
    s.listen.on_speech_start().await;
    after(2).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn speech_in_the_follow_up_window_holds_neither_the_window_nor_a_short_pause() {
    // 10 s, the shortest choice of the settings, inside the 20 s window.
    let mut s = setup_with(ListenTimeouts {
        auto_pause: Duration::from_secs(10),
        ..ListenTimeouts::default()
    });
    woken(&mut s).await;
    s.listen.on_answer_spoken().await;
    talking_in_the_room(&s, 9_999).await;
    assert!(s.listen.hears_requests());
    assert_eq!(s.listen.state(), ListenState::Active);
    s.listen.on_speech_start().await;
    after(2).await;
    rested(&mut s);
    // The utterance under way is not heard once at rest.
    assert!(
        !s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn speech_does_not_hold_the_follow_up_window() {
    let mut s = setup();
    woken(&mut s).await;
    s.listen.on_answer_spoken().await;
    talking_in_the_room(&s, 19_999).await;
    assert!(s.listen.hears_requests());
    after(2).await;
    assert!(!s.listen.hears_requests());
    // The utterance started in the window may still give its transcript:
    // speech that goes on is that utterance, awaited until the wait's end,
    // never longer.
    assert_eq!(s.listen.state(), ListenState::Active);
    for _ in 0..10 {
        s.listen.on_speech_start().await;
        after(2_000).await;
    }
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2_000).await;
    rested(&mut s);
    assert!(
        !s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn the_shortcut_opens_only_the_window() {
    let mut s = setup();
    assert_eq!(
        s.listen.wake(WakeSource::Shortcut).await,
        ListenState::Active
    );
    assert!(matches!(
        s.events.try_recv().unwrap().event,
        Event::ListenState { .. }
    ));
    assert!(matches!(
        s.events.try_recv().unwrap().event,
        Event::ListenWoke { .. }
    ));
    after(8_001).await;
    assert!(
        !s.listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn no_pause_while_a_turn_runs_and_the_minute_counts_from_its_end() {
    let mut s = setup_with_long_windows();
    woken(&mut s).await;
    let turn = TurnId::new("t1");
    s.listen.on_turn_started(turn.clone()).await;
    // Tools may take minutes (12 steps, 30 s each).
    after(300_000).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.events.try_recv().is_err());
    s.listen.on_turn_ended(&turn).await;
    // The answer, only shown, opens the follow-up window.
    after(19_999).await;
    assert!(s.listen.hears_requests());
    after(40_000).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn no_pause_while_jarvis_speaks() {
    let mut s = setup_with_long_windows();
    woken(&mut s).await;
    let turn = TurnId::new("t1");
    s.listen.on_turn_started(turn.clone()).await;
    s.listen.on_tts_started().await;
    s.listen.on_turn_ended(&turn).await;
    // A long answer read after the turn ended.
    after(90_000).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.events.try_recv().is_err());
    s.listen.on_answer_spoken().await;
    after(59_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn a_wake_during_a_turn_does_not_arm_the_pause() {
    let mut s = setup();
    s.listen.on_turn_started(TurnId::new("t1")).await;
    woken(&mut s).await;
    after(120_000).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.events.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn a_late_turn_end_never_ends_the_new_turn() {
    let mut s = setup_with_long_windows();
    woken(&mut s).await;
    let first = TurnId::new("t1");
    let second = TurnId::new("t2");
    s.listen.on_turn_started(first.clone()).await;
    s.listen.on_turn_started(second.clone()).await;
    // A late end of `first` must not clear `second` or start the idle pause.
    s.listen.on_turn_ended(&first).await;
    after(120_000).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(s.events.try_recv().is_err());

    // Once `second` ends, the minute counts from its end.
    s.listen.on_turn_ended(&second).await;
    after(59_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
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
