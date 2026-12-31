//! The listening controller's states and timers: a child
//! module of `listen`, so its tests reach the private timers.

use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{VoiceError, VoiceInfo};

use super::{
    Arc, Deadline, Event, EventBus, ListenController, ListenState, ListenTimeouts, Request,
    SESSION_END, TurnId, VoiceLink, WakeSource, schedule,
};
use tokio_util::sync::CancellationToken;

use ListenState::{Active, Idle, Paused};

type Events = tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>;

fn controller() -> (Arc<ListenController>, Arc<MockVoiceLink>, Events) {
    let voice = Arc::new(MockVoiceLink::default());
    let bus = EventBus::new();
    let events = bus.subscribe();
    let listen = ListenController::new(voice.clone(), bus, ListenTimeouts::default());
    (listen, voice, events)
}

#[tokio::test]
async fn a_new_state_is_published_and_sent_to_the_voice() {
    let (listen, voice, mut events) = controller();
    assert_eq!(listen.state(), Idle);
    for (state, request) in [
        (Active, Request::Wake(WakeSource::Shortcut)),
        (Paused, Request::Pause),
        (Idle, Request::Stop),
    ] {
        assert_eq!(listen.apply(request).await, state);
        assert_eq!(listen.state(), state);
        assert_eq!(voice.listen_state(), state);
        assert_eq!(
            events.try_recv().unwrap().event,
            Event::ListenState { state }
        );
    }
}

#[tokio::test]
async fn a_request_that_changes_nothing_publishes_nothing() {
    let (listen, voice, mut events) = controller();
    assert_eq!(listen.pause().await, Idle);
    assert_eq!(listen.stop().await, Idle);
    assert!(events.try_recv().is_err());

    listen.wake(WakeSource::Shortcut).await;
    let published: Vec<Event> = std::iter::from_fn(|| events.try_recv().ok())
        .map(|envelope| envelope.event)
        .collect();
    assert_eq!(
        published,
        [
            Event::ListenState { state: Active },
            Event::ListenWoke {
                source: WakeSource::Shortcut
            }
        ]
    );
    // Told by someone else, as a test may: a second wake does not tell
    // the voice again, nor publish a state.
    voice.set_listen_state(Idle).await;
    assert_eq!(listen.wake(WakeSource::WakeWord).await, Active);
    assert_eq!(
        events.try_recv().unwrap().event,
        Event::ListenWoke {
            source: WakeSource::WakeWord
        }
    );
    assert!(events.try_recv().is_err());
    assert_eq!(voice.listen_state(), Idle);
}

/// The HUD shows every wake, a wake in a conversation already
/// listening included, though it changes no state.
#[tokio::test]
async fn every_wake_is_published_even_when_already_listening() {
    let (listen, _voice, mut events) = controller();
    listen.wake(WakeSource::WakeWord).await;
    listen.wake(WakeSource::WakeWord).await;
    let woke = std::iter::from_fn(|| events.try_recv().ok())
        .filter(|envelope| matches!(envelope.event, Event::ListenWoke { .. }))
        .inspect(|envelope| assert_eq!(envelope.turn_id, None))
        .count();
    assert_eq!(woke, 2);
}

/// During the first-launch journey the microphone step hears the name,
/// and Jarvis opens no conversation; once awake, a wake listens again.
#[tokio::test]
async fn asleep_a_wake_is_published_and_opens_no_conversation() {
    let (listen, voice, mut events) = controller();
    listen.sleep();

    assert_eq!(listen.wake(WakeSource::WakeWord).await, Idle);
    assert!(!listen.hears_requests());
    assert_eq!(voice.listen_state(), Idle);
    assert_eq!(
        events.try_recv().unwrap().event,
        Event::ListenWoke {
            source: WakeSource::WakeWord
        }
    );
    assert!(events.try_recv().is_err());

    listen.awaken();
    assert_eq!(listen.wake(WakeSource::WakeWord).await, Active);
    assert!(listen.hears_requests());
}

#[tokio::test]
async fn only_an_active_conversation_hears_requests() {
    let (listen, _voice, _events) = controller();
    assert!(!listen.hears_requests());
    listen.wake(WakeSource::WakeWord).await;
    assert!(listen.hears_requests());
    listen.pause().await;
    assert!(!listen.hears_requests());
}

/// A voice that never answers `set_listen_state`.
struct DeafVoice;

#[async_trait::async_trait]
impl VoiceLink for DeafVoice {
    async fn speak(
        &self,
        _text: String,
        _turn_id: jarvis_protocol::TurnId,
        _lang: jarvis_protocol::Lang,
    ) -> Result<(), jarvis_protocol::VoiceError> {
        Ok(())
    }
    async fn end_turn(&self, _turn_id: jarvis_protocol::TurnId) {}
    async fn stop(&self) {}
    async fn stop_turn(&self, _turn_id: jarvis_protocol::TurnId) {}
    async fn set_mode(
        &self,
        _mode: jarvis_protocol::VoiceMode,
    ) -> Result<(), jarvis_protocol::VoiceError> {
        Ok(())
    }
    async fn set_listen_state(&self, _state: ListenState) {
        std::future::pending::<()>().await;
    }
    async fn push_to_talk(&self, _pressed: bool, _press: u32) {}
    async fn configure(
        &self,
        _settings: &jarvis_protocol::CoreSettings,
    ) -> Result<(), jarvis_protocol::VoiceError> {
        Ok(())
    }
    async fn input_devices(&self) -> Vec<jarvis_protocol::AudioDevice> {
        Vec::new()
    }
    async fn voices(&self) -> Result<Vec<VoiceInfo>, VoiceError> {
        Ok(Vec::new())
    }
    async fn report_levels(&self, _enabled: bool) {}
    fn levels(&self) -> tokio::sync::watch::Receiver<jarvis_protocol::VoiceLevels> {
        tokio::sync::watch::Sender::new(jarvis_protocol::VoiceLevels::default()).subscribe()
    }
    fn take_events(
        &self,
    ) -> Option<tokio::sync::mpsc::UnboundedReceiver<jarvis_protocol::VoiceEvent>> {
        None
    }
}

#[tokio::test]
async fn a_call_dropped_while_the_voice_is_told_records_nothing() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let listen = ListenController::new(Arc::new(DeafVoice), bus, ListenTimeouts::default());
    // Dropped while the voice is told, as a cancelled caller does: the
    // state stays as it was, so the same request made again sends it.
    let dropped = tokio::time::timeout(
        std::time::Duration::from_millis(10),
        listen.wake(WakeSource::Shortcut),
    )
    .await;
    assert!(dropped.is_err());
    assert_eq!(listen.state(), Idle);
    assert!(events.try_recv().is_err());
}

/// The timer of a window replaced by a new wake is cancelled under
/// the timers' lock. Its expiry, due at the same instant as the new
/// window, must not close the window the wake just opened: that would leave
/// no request heard without the wake word until the next wake.
#[tokio::test]
async fn an_expiry_of_a_replaced_window_leaves_the_new_one_open() {
    let (listen, _voice, _events) = controller();
    listen.wake(WakeSource::WakeWord).await;
    assert!(listen.hears_requests());

    // The token of the window the wake above replaced.
    let replaced = CancellationToken::new();
    replaced.cancel();
    listen.expire(Deadline::Window, &replaced).await;
    assert!(
        listen.hears_requests(),
        "the replaced window's expiry closed the new one"
    );
}

#[tokio::test(start_paused = true)]
async fn a_late_tts_ended_after_a_cut_returns_to_rest_once_the_window_ended() {
    let (listen, voice, _events) = controller();
    listen.on_tts_started().await;
    assert!(listen.cut_speech());
    listen.wake(WakeSource::Shortcut).await;

    // The wake's window ends while `speaking` still holds Jarvis awake.
    tokio::time::sleep(ListenTimeouts::default().idle * 2).await;
    assert_eq!(listen.state(), Active);
    assert!(!listen.hears_requests());

    listen.on_answer_spoken().await;
    assert_eq!(listen.state(), Idle);
    assert_eq!(voice.listen_state(), Idle);
}

#[tokio::test(start_paused = true)]
async fn a_late_tts_ended_after_a_cut_awaits_an_utterance_started_in_the_window() {
    let (listen, voice, _events) = controller();
    let idle = ListenTimeouts::default().idle;
    listen.on_tts_started().await;
    assert!(listen.cut_speech());
    listen.wake(WakeSource::Shortcut).await;
    listen.on_speech_start().await;

    tokio::time::advance(idle + std::time::Duration::from_millis(1)).await;
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    assert_eq!(listen.state(), Active);
    assert!(!listen.hears_requests());

    // The utterance started in the window is still awaited once the cut
    // speech ends, then returns to rest when no transcript arrives.
    listen.on_answer_spoken().await;
    assert_eq!(listen.state(), Active);

    let wait = schedule::TRANSCRIPT_WAIT + std::time::Duration::from_millis(1);
    tokio::time::advance(wait).await;
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    assert_eq!(listen.state(), Idle);
    assert_eq!(voice.listen_state(), Idle);
}

#[tokio::test]
async fn a_question_opens_no_window_while_the_microphone_is_closed() {
    // A request said with the push-to-talk key, let go since: its turn asks.
    for hands_free in [true, false] {
        let (listen, _voice, _events) = controller();
        listen.set_hands_free(hands_free).await;
        listen.press_key().await;
        listen.on_turn_started(TurnId::new("t1")).await;
        let press = listen.release_key().await;
        listen.voice_released(press).await;
        assert_eq!(listen.state(), Active, "the turn runs");
        listen.on_question().await;
        assert_eq!(listen.hears_requests(), hands_free);
    }
}

fn published(events: &mut Events) -> Vec<Event> {
    std::iter::from_fn(|| events.try_recv().ok())
        .map(|envelope| envelope.event)
        .collect()
}

#[tokio::test]
async fn a_partial_at_rest_is_not_published_but_an_empty_one_is() {
    let (listen, _voice, mut events) = controller();
    listen.partial("Jarvis a dit bonjour".into());
    listen.partial("bonjour".into());
    assert_eq!(published(&mut events), []);
    listen.partial(String::new());
    assert_eq!(
        published(&mut events),
        [Event::ListenPartial {
            text: String::new()
        }]
    );
}

#[tokio::test]
async fn a_partial_in_a_wake_window_is_published_except_sounds() {
    let (listen, _voice, mut events) = controller();
    listen.wake(WakeSource::Shortcut).await;
    published(&mut events);
    listen.partial("bonjour".into());
    assert_eq!(
        published(&mut events),
        [Event::ListenPartial {
            text: "bonjour".into()
        }]
    );
    listen.partial("euh".into());
    assert_eq!(published(&mut events), []);
    listen.partial(String::new());
    assert_eq!(
        published(&mut events),
        [Event::ListenPartial {
            text: String::new()
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn a_partial_outside_a_window_is_not_published() {
    let (listen, _voice, mut events) = controller();
    listen.wake(WakeSource::Shortcut).await;
    let turn = TurnId::new("t1");
    listen.on_turn_started(turn.clone()).await;
    // The wake's window ends while the turn holds Jarvis awake.
    tokio::time::sleep(ListenTimeouts::default().idle * 2).await;
    listen.on_speech_start().await;
    published(&mut events);
    assert_eq!(listen.state(), Active);
    listen.partial("bonjour".into());
    assert_eq!(published(&mut events), []);
}

#[tokio::test]
async fn a_partial_in_a_follow_up_window_needs_a_cut_or_the_held_key() {
    let (listen, _voice, mut events) = controller();
    listen.wake(WakeSource::Shortcut).await;
    let turn = TurnId::new("t1");
    listen.on_turn_started(turn.clone()).await;
    listen.on_turn_ended(&turn).await;
    listen.on_speech_start().await;
    published(&mut events);
    listen.partial("bonjour".into());
    assert_eq!(published(&mut events), []);
    listen.on_barge_in().await;
    listen.partial("bonjour".into());
    assert_eq!(
        published(&mut events),
        [Event::ListenPartial {
            text: "bonjour".into()
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn a_delay_past_instant_range_does_not_panic_and_session_end_still_closes() {
    let (listen, voice, _events) = controller();
    // Both the maximum wire delay (`2^53 - 1` ms, which overflows Windows's
    // `Instant`) and `Duration::MAX` (which overflows every OS's `Instant`).
    for huge in [
        std::time::Duration::from_millis((1_u64 << 53) - 1),
        std::time::Duration::MAX,
    ] {
        listen.set_timeouts(ListenTimeouts {
            idle: huge,
            follow_up: huge,
            auto_pause: huge,
            session_end: SESSION_END,
        });
        assert_eq!(listen.wake(WakeSource::Shortcut).await, Active);
        assert!(listen.hears_requests());
        let turn = TurnId::new("t1");
        listen.on_turn_started(turn.clone()).await;
        listen.on_turn_ended(&turn).await;
        assert!(listen.hears_requests());

        tokio::time::advance(SESSION_END + std::time::Duration::from_millis(1)).await;
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        assert_eq!(listen.state(), Idle);
        assert_eq!(voice.listen_state(), Idle);
        assert!(listen.take_session_due());
    }
}
