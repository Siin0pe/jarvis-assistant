//! [`ListenController`]: the listening states IDLE, ACTIVE and PAUSED
//! (spec §6.2, §7; EF-25 to EF-27). The core owns them: the voice chain never
//! changes state by itself, it is told each new state through
//! [`VoiceLink::set_listen_state`].
//!
//! The session is not here: the orchestrator keeps it on a pause and closes
//! it on a stop, so this module depends on the bus and the voice port only.

use std::sync::{Arc, Weak};
use std::time::Duration;

use jarvis_protocol::{Event, ListenState, VoiceLink};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use crate::clock::Clock;
use crate::events::EventBus;

mod timeouts;
mod timers;

pub use timeouts::ListenTimeouts;
use timers::{Armed, Deadline, Timers};

/// What woke Jarvis up (EF-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WakeSource {
    /// The wake word « Jarvis » (`voice.wake`).
    WakeWord,
    /// The activation shortcut, or `listen.wake` from the HUD or a widget.
    Shortcut,
}

/// A request to change the listening state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    Wake,
    Pause,
    Stop,
}

/// The state after `request` in `state`: the whole state machine.
///
/// A wake opens or resumes a conversation; a pause keeps it, and with no
/// conversation (`Idle`) there is nothing to pause; a stop ends it.
fn next(state: ListenState, request: Request) -> ListenState {
    match (state, request) {
        (_, Request::Wake) => ListenState::Active,
        (ListenState::Idle, Request::Pause) | (_, Request::Stop) => ListenState::Idle,
        (ListenState::Active | ListenState::Paused, Request::Pause) => ListenState::Paused,
    }
}

/// Conducts the listening states (EF-25 to EF-28), from the wake word, the
/// shortcuts, the HUD's commands and the voice's direct commands, and their
/// timers (JAR-107).
///
/// Each new state is published as `listen.state` and sent to the voice
/// chain. A request that leaves the state as it is (a wake while active, a
/// pause at rest) publishes and sends nothing.
///
/// Out of a conversation (`Idle`) and in a pause, only the wake word and the
/// shortcut count (EF-25). In a conversation (`Active`), Jarvis hears a
/// request without the wake word only inside a listening window (JAR-15,
/// decided 2026-12-05): [`ListenTimeouts::idle`] after a wake, and
/// [`ListenTimeouts::follow_up`] after Jarvis spoke. Outside of them the
/// conversation stays open, but « Jarvis » must be said again. Without an
/// exchange for [`ListenTimeouts::auto_pause`], the conversation pauses
/// (EF-28); never while a turn runs or Jarvis speaks. A barge-in still cuts
/// an answer being spoken, whatever the state (EF-05).
///
/// The timers run on tokio's clock, each in a task that holds the
/// controller weakly and no lock while it waits; replacing or clearing a
/// timer cancels its task.
///
/// # Panics
///
/// The inputs that arm a timer ([`wake`](Self::wake),
/// [`on_speech_start`](Self::on_speech_start),
/// [`on_activity`](Self::on_activity),
/// [`on_turn_ended`](Self::on_turn_ended),
/// [`on_answer_spoken`](Self::on_answer_spoken)) spawn a tokio task, and
/// panic when called outside a tokio runtime.
pub struct ListenController {
    voice: Arc<dyn VoiceLink>,
    bus: EventBus,
    clock: Arc<dyn Clock>,
    timeouts: ListenTimeouts,
    /// The state, read without waiting by [`state`](Self::state). Changed
    /// only once the voice has it.
    state: Mutex<ListenState>,
    /// Held from reading the state to recording the new one: two requests
    /// at once reach the voice in order, each from the state the other left.
    /// Telling the voice is a short call (it sets a flag of the listening
    /// thread).
    order: tokio::sync::Mutex<()>,
    /// When the last exchange (a request or an answer) happened, in epoch
    /// milliseconds.
    last_activity_ms: Mutex<Option<u64>>,
    /// The listening window and the automatic pause. Never held with
    /// `state`, nor across a wait.
    timers: Mutex<Timers>,
    /// The controller itself, for the timers' tasks.
    me: Weak<Self>,
}

impl std::fmt::Debug for ListenController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListenController")
            .field("state", &*self.state.lock())
            .field("timeouts", &self.timeouts)
            .finish_non_exhaustive()
    }
}

impl ListenController {
    /// A controller at rest (`Idle`), as the voice chain starts, telling
    /// `voice`, publishing on `bus` and timing with `timeouts`.
    #[must_use]
    pub fn new(
        voice: Arc<dyn VoiceLink>,
        bus: EventBus,
        clock: Arc<dyn Clock>,
        timeouts: ListenTimeouts,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            voice,
            bus,
            clock,
            timeouts,
            state: Mutex::new(ListenState::Idle),
            order: tokio::sync::Mutex::new(()),
            last_activity_ms: Mutex::new(None),
            timers: Mutex::new(Timers::default()),
            me: me.clone(),
        })
    }

    /// The current state.
    #[must_use]
    pub fn state(&self) -> ListenState {
        *self.state.lock()
    }

    /// Whether Jarvis hears a request without the wake word now: in a
    /// conversation (`Active`), inside a listening window. At rest and in a
    /// pause, a transcript is another voice in the room (EF-25).
    #[must_use]
    pub fn hears_requests(&self) -> bool {
        self.state() == ListenState::Active && self.timers.lock().window.is_some()
    }

    /// Wakes Jarvis (EF-01): opens a conversation from `Idle`, resumes the
    /// paused one (EF-26), and opens a listening window of
    /// [`ListenTimeouts::idle`] for the first word, even when already
    /// active. The utterance that carried the wake word is heard however
    /// late its transcript comes: its speech started before the wake word
    /// was recognized. Returns the new state.
    pub async fn wake(&self, source: WakeSource) -> ListenState {
        tracing::debug!(?source, "wake");
        let state = self.apply(Request::Wake).await;
        if source == WakeSource::WakeWord {
            self.timers.lock().utterance_in_window = state == ListenState::Active;
        }
        state
    }

    /// Stops listening and keeps the conversation (EF-26); at rest, nothing
    /// changes. Returns the new state.
    pub async fn pause(&self) -> ListenState {
        self.apply(Request::Pause).await
    }

    /// Stops listening (EF-27). The orchestrator closes the session. Returns
    /// the new state.
    pub async fn stop(&self) -> ListenState {
        self.apply(Request::Stop).await
    }

    /// The voice heard speech start (`voice.speech_start`). Inside a
    /// window, the utterance will be heard whenever its transcript comes,
    /// and the automatic pause counts again from now: a request said just
    /// before a deadline is not lost. Outside, it is someone else.
    pub fn on_speech_start(&self) {
        let active = self.state() == ListenState::Active;
        let mut timers = self.timers.lock();
        timers.utterance_in_window = active && timers.window.is_some();
        if timers.utterance_in_window {
            self.arm_auto_pause(&mut timers);
        }
    }

    /// Whether the transcript that just came (`voice.final`) is a request:
    /// in a conversation, said inside a window, or started in one. Consumes
    /// the utterance.
    pub fn hears_final(&self) -> bool {
        let active = self.state() == ListenState::Active;
        let mut timers = self.timers.lock();
        let heard = timers.window.is_some() || timers.utterance_in_window;
        timers.utterance_in_window = false;
        active && heard
    }

    /// An exchange happened now. The automatic pause (EF-28) counts from
    /// the last one.
    pub fn on_activity(&self) {
        *self.last_activity_ms.lock() = Some(self.clock.now_ms());
        if self.state() == ListenState::Active {
            let mut timers = self.timers.lock();
            self.arm_auto_pause(&mut timers);
        }
    }

    /// A turn started (a request, an exchange): the automatic pause waits
    /// for its end, however long its tools take.
    pub fn on_turn_started(&self) {
        *self.last_activity_ms.lock() = Some(self.clock.now_ms());
        let mut timers = self.timers.lock();
        timers.turn_running = true;
        timers.auto_pause = None;
    }

    /// The turn ended: its answer is an exchange, and in a conversation a
    /// follow-up window of [`ListenTimeouts::follow_up`] opens, so an
    /// answer only shown (the voice off) gets one too. A spoken answer
    /// opens it again from the end of its speech.
    pub fn on_turn_ended(&self) {
        self.timers.lock().turn_running = false;
        self.answered();
    }

    /// Jarvis started speaking (`tts.started`): the automatic pause waits
    /// for the end of the speech.
    pub fn on_speech_started(&self) {
        let mut timers = self.timers.lock();
        timers.speaking = true;
        timers.auto_pause = None;
    }

    /// Jarvis finished speaking (`tts.ended`: an answer, a reminder): an
    /// exchange, and in a conversation a follow-up window of
    /// [`ListenTimeouts::follow_up`] opens.
    pub fn on_answer_spoken(&self) {
        self.timers.lock().speaking = false;
        self.answered();
    }

    /// An answer came: the minute starts again, and the follow-up window
    /// opens.
    fn answered(&self) {
        self.on_activity();
        if self.state() == ListenState::Active {
            let mut timers = self.timers.lock();
            self.arm(&mut timers, Deadline::Window, self.timeouts.follow_up);
        }
    }

    /// Closes the listening window (« merci », « c'est bon »): the
    /// conversation stays open, and the next request needs « Jarvis ».
    pub fn close_window(&self) {
        let mut timers = self.timers.lock();
        timers.window = None;
        timers.utterance_in_window = false;
    }

    /// When the last exchange happened, `None` before any.
    #[must_use]
    pub fn last_activity_ms(&self) -> Option<u64> {
        *self.last_activity_ms.lock()
    }

    /// Tells the voice the new state, then records and publishes it.
    ///
    /// Cancel safe: a call dropped while the voice is told records nothing,
    /// so the same request made again sends the change again, where one
    /// recorded first would have found nothing to change.
    async fn apply(&self, request: Request) -> ListenState {
        let _order = self.order.lock().await;
        self.apply_in_order(request).await
    }

    /// [`apply`](Self::apply), with `order` held by the caller.
    async fn apply_in_order(&self, request: Request) -> ListenState {
        let before = self.state();
        let after = next(before, request);
        if after != before {
            self.voice.set_listen_state(after).await;
            *self.state.lock() = after;
            self.bus.publish(None, Event::ListenState { state: after });
        }
        let mut timers = self.timers.lock();
        if after != ListenState::Active {
            timers.clear();
        } else if request == Request::Wake {
            timers.utterance_in_window = false;
            self.arm(&mut timers, Deadline::Window, self.timeouts.idle);
            self.arm_auto_pause(&mut timers);
        }
        after
    }

    /// Arms the automatic pause, unless a turn or the speech holds it off:
    /// their end arms it.
    fn arm_auto_pause(&self, timers: &mut Timers) {
        if timers.busy() {
            timers.auto_pause = None;
        } else {
            self.arm(timers, Deadline::AutoPause, self.timeouts.auto_pause);
        }
    }

    /// Arms `deadline` to fire `after` from now, replacing (and so
    /// cancelling) the one in place.
    fn arm(&self, timers: &mut Timers, deadline: Deadline, after: Duration) {
        timers.armed += 1;
        let generation = timers.armed;
        let cancel = CancellationToken::new();
        let cancelled = cancel.clone();
        let me = Weak::clone(&self.me);
        let at = tokio::time::Instant::now() + after;
        tokio::spawn(async move {
            tokio::select! {
                () = cancelled.cancelled() => {}
                () = tokio::time::sleep_until(at) => {
                    if let Some(me) = me.upgrade() {
                        me.expire(deadline, generation).await;
                    }
                }
            }
        });
        *timers.slot(deadline) = Some(Armed::new(generation, cancel.drop_guard()));
    }

    /// `deadline` came for the timer `generation`: acts if it is still the
    /// one in place.
    async fn expire(&self, deadline: Deadline, generation: u64) {
        match deadline {
            Deadline::Window => {
                let mut timers = self.timers.lock();
                if timers.is_current(deadline, generation) {
                    timers.window = None;
                    tracing::debug!("listening window closed");
                }
            }
            Deadline::AutoPause => {
                // The check and the pause in one hold of `order`: no wake
                // or stop comes between them.
                let _order = self.order.lock().await;
                if !self.timers.lock().is_current(deadline, generation) {
                    return;
                }
                tracing::debug!("no exchange, automatic pause");
                self.apply_in_order(Request::Pause).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use std::sync::atomic::{AtomicU64, Ordering};

    use jarvis_protocol::mock::MockVoiceLink;

    use super::*;

    use ListenState::{Active, Idle, Paused};

    #[test]
    fn every_transition() {
        for (state, request, after) in [
            (Idle, Request::Wake, Active),
            (Idle, Request::Pause, Idle),
            (Idle, Request::Stop, Idle),
            (Active, Request::Wake, Active),
            (Active, Request::Pause, Paused),
            (Active, Request::Stop, Idle),
            (Paused, Request::Wake, Active),
            (Paused, Request::Pause, Paused),
            (Paused, Request::Stop, Idle),
        ] {
            assert_eq!(next(state, request), after, "{state:?} + {request:?}");
        }
    }

    /// A clock the test moves.
    #[derive(Debug, Default)]
    struct TestClock(AtomicU64);

    impl Clock for TestClock {
        fn now_ms(&self) -> u64 {
            self.0.load(Ordering::Relaxed)
        }
    }

    type Events = tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>;

    fn controller() -> (
        Arc<ListenController>,
        Arc<MockVoiceLink>,
        Events,
        Arc<TestClock>,
    ) {
        let voice = Arc::new(MockVoiceLink::default());
        let bus = EventBus::new();
        let events = bus.subscribe();
        let clock = Arc::new(TestClock::default());
        let listen =
            ListenController::new(voice.clone(), bus, clock.clone(), ListenTimeouts::default());
        (listen, voice, events, clock)
    }

    #[tokio::test]
    async fn a_new_state_is_published_and_sent_to_the_voice() {
        let (listen, voice, mut events, _clock) = controller();
        assert_eq!(listen.state(), Idle);
        for (state, request) in [
            (Active, Request::Wake),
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
        let (listen, voice, mut events, _clock) = controller();
        assert_eq!(listen.pause().await, Idle);
        assert_eq!(listen.stop().await, Idle);
        assert!(events.try_recv().is_err());

        listen.wake(WakeSource::Shortcut).await;
        events.try_recv().unwrap();
        // Told by someone else, as a test may: a second wake does not tell
        // the voice again.
        voice.set_listen_state(Idle).await;
        assert_eq!(listen.wake(WakeSource::WakeWord).await, Active);
        assert!(events.try_recv().is_err());
        assert_eq!(voice.listen_state(), Idle);
    }

    #[tokio::test]
    async fn only_an_active_conversation_hears_requests() {
        let (listen, _voice, _events, _clock) = controller();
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
        async fn set_mode(
            &self,
            _mode: jarvis_protocol::VoiceMode,
        ) -> Result<(), jarvis_protocol::VoiceError> {
            Ok(())
        }
        async fn set_listen_state(&self, _state: ListenState) {
            std::future::pending::<()>().await;
        }
        async fn push_to_talk(&self, _pressed: bool) {}
        async fn configure(
            &self,
            _settings: &jarvis_protocol::CoreSettings,
        ) -> Result<(), jarvis_protocol::VoiceError> {
            Ok(())
        }
        async fn input_devices(&self) -> Vec<jarvis_protocol::AudioDevice> {
            Vec::new()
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
        let listen = ListenController::new(
            Arc::new(DeafVoice),
            bus,
            Arc::new(TestClock::default()),
            ListenTimeouts::default(),
        );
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

    #[test]
    fn activity_keeps_the_last_exchange_from_the_clock() {
        let (listen, _voice, _events, clock) = controller();
        assert_eq!(listen.last_activity_ms(), None);
        clock.0.store(1_000, Ordering::Relaxed);
        listen.on_activity();
        clock.0.store(2_500, Ordering::Relaxed);
        listen.on_activity();
        assert_eq!(listen.last_activity_ms(), Some(2_500));
    }
}
