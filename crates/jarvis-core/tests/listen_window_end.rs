//! The end of a listening window, on tokio's paused clock: « Jarvis »
//! said alone awaits no transcript (the wake word is read from it,
//! ADR-0080), and an utterance started in the window that gives none (a
//! cough, a breath, Jarvis's echo) still ends in rest. Awake, Jarvis never
//! drops a request while showing that he listens.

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
    assert!(!s.listen.hears_final(FollowUp::Answers).await);
}

#[tokio::test(start_paused = true)]
async fn the_request_said_with_the_name_is_heard() {
    let mut s = setup();
    // « Jarvis, quelle heure est-il ? »: `voice.wake`, then its request.
    woken(&mut s).await;
    assert!(s.listen.hears_final(FollowUp::Answers).await);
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
async fn after_a_cough_in_the_window_the_next_request_is_never_dropped_while_awake() {
    let mut s = setup();
    woken(&mut s).await;
    after(7_000).await;
    s.listen.on_speech_start().await;
    after(2_000).await;
    // The request, said once the window ended: Jarvis goes back to rest
    // at its start, and shows it, rather than drop it while awake.
    s.listen.on_speech_start().await;
    rested(&mut s);
    assert!(!s.listen.hears_final(FollowUp::Answers).await);
    assert_eq!(s.listen.state(), ListenState::Idle);
}

#[tokio::test(start_paused = true)]
async fn a_transcript_not_heard_while_awake_takes_jarvis_back_to_rest() {
    // The utterance awaited gives its transcript, then another comes whose
    // speech the voice never reported as started: not a request, and
    // Jarvis does not stay awake.
    let mut s = setup();
    woken(&mut s).await;
    after(7_000).await;
    s.listen.on_speech_start().await;
    after(2_000).await;
    assert!(s.listen.hears_final(FollowUp::Answers).await);
    assert!(!s.listen.hears_final(FollowUp::Answers).await);
    rested(&mut s);
}
