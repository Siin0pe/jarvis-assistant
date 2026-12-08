//! [`ListenController`]: the listening states IDLE, ACTIVE and PAUSED
//! (spec §6.2, §7; EF-25 to EF-27). The core owns them: the voice chain never
//! changes state by itself, it is told each new state through
//! [`VoiceLink::set_listen_state`].
//!
//! The session is not here: the orchestrator keeps it on a pause and closes
//! it on a stop, so this module depends on the bus and the voice port only.

use std::sync::{Arc, Weak};
use std::time::Duration;

use jarvis_protocol::{Event, ListenState, VoiceLink, WakeSource};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use crate::events::EventBus;

mod timeouts;
mod timers;
mod transition;

pub use timeouts::ListenTimeouts;
use timers::{Deadline, Timers};
use transition::{Request, next};

/// Conducts the listening states (EF-25 to EF-28), from the wake word, the
/// shortcuts, the HUD's commands and the voice's direct commands, and their
/// timers (JAR-107).
///
/// Each new state is published as `listen.state` and sent to the voice
/// chain. A request that leaves the state as it is (a wake while active, a
/// pause at rest) publishes no state and sends nothing; a wake is still
/// published, as `listen.woke` (JAR-183).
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
    /// Changed by `settings.update`; a timer already armed keeps its end.
    timeouts: Mutex<ListenTimeouts>,
    /// The state, read without waiting by [`state`](Self::state). Changed
    /// only once the voice has it.
    state: Mutex<ListenState>,
    /// Held from reading the state to recording the new one: two requests
    /// at once reach the voice in order, each from the state the other left.
    /// Telling the voice is a short call (it sets a flag of the listening
    /// thread).
    order: tokio::sync::Mutex<()>,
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
            .field("timeouts", &*self.timeouts.lock())
            .finish_non_exhaustive()
    }
}

impl ListenController {
    /// A controller at rest (`Idle`), as the voice chain starts, telling
    /// `voice`, publishing on `bus` and timing with `timeouts`.
    #[must_use]
    pub fn new(voice: Arc<dyn VoiceLink>, bus: EventBus, timeouts: ListenTimeouts) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            voice,
            bus,
            timeouts: Mutex::new(timeouts),
            state: Mutex::new(ListenState::Idle),
            order: tokio::sync::Mutex::new(()),
            timers: Mutex::new(Timers::default()),
            me: me.clone(),
        })
    }

    /// New timers (`settings.update`, JAR-149), for the next window or
    /// pause armed: one already running keeps its end.
    pub fn set_timeouts(&self, timeouts: ListenTimeouts) {
        *self.timeouts.lock() = timeouts;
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
    ///
    /// Each wake is published as `listen.woke`, after the `listen.state` it
    /// caused if any: a wake in a conversation already listening changes no
    /// state, and the HUD must still show at once that Jarvis heard its name
    /// (JAR-183).
    pub async fn wake(&self, source: WakeSource) -> ListenState {
        tracing::debug!(?source, "wake");
        let state = {
            let _order = self.order.lock().await;
            let state = self.apply_in_order(Request::Wake).await;
            self.bus.publish(None, Event::ListenWoke { source });
            state
        };
        if source == WakeSource::WakeWord {
            // Unlike the shortcut's, set once the state is applied.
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

    /// An exchange that is not a turn happened now (a card answered by
    /// voice, an answer said again): in a conversation, the minute (EF-28)
    /// starts again.
    pub fn on_activity(&self) {
        if self.state() == ListenState::Active {
            let mut timers = self.timers.lock();
            self.arm_auto_pause(&mut timers);
        }
    }

    /// A turn started (a request, an exchange): the automatic pause waits
    /// for its end, however long its tools take.
    pub fn on_turn_started(&self) {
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
    pub fn on_tts_started(&self) {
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

    /// An answer came, an exchange: in a conversation, the minute (EF-28)
    /// starts again and the follow-up window opens.
    fn answered(&self) {
        if self.state() == ListenState::Active {
            let mut timers = self.timers.lock();
            self.arm_auto_pause(&mut timers);
            self.arm(
                &mut timers,
                Deadline::Window,
                self.timeouts.lock().follow_up,
            );
        }
    }

    /// Jarvis answered a command without a turn (« nouvelle conversation »,
    /// JAR-191): in a conversation, a follow-up window opens, as after any
    /// answer.
    pub fn open_follow_up(&self) {
        self.answered();
    }

    /// Closes the listening window (« merci », « c'est bon »): the
    /// conversation stays open, and the next request needs « Jarvis ».
    pub fn close_window(&self) {
        let mut timers = self.timers.lock();
        timers.window = None;
        timers.utterance_in_window = false;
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
            self.arm(&mut timers, Deadline::Window, self.timeouts.lock().idle);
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
            self.arm(timers, Deadline::AutoPause, self.timeouts.lock().auto_pause);
        }
    }

    /// Arms `deadline` to fire `after` from now, replacing (and so
    /// cancelling) the one in place.
    fn arm(&self, timers: &mut Timers, deadline: Deadline, after: Duration) {
        let cancel = CancellationToken::new();
        let token = cancel.clone();
        let me = Weak::clone(&self.me);
        let at = tokio::time::Instant::now() + after;
        tokio::spawn(async move {
            // Only the sleep is cancelled: once due, the expiry runs to its
            // end, even when it clears its own timer.
            let due = token
                .clone()
                .run_until_cancelled_owned(tokio::time::sleep_until(at))
                .await;
            if let (Some(()), Some(me)) = (due, me.upgrade()) {
                me.expire(deadline, &token).await;
            }
        });
        *timers.slot(deadline) = Some(cancel.drop_guard());
    }

    /// `deadline` came for the timer of `token`: acts if it is still the
    /// one in place. A timer replaced or cleared had its token cancelled,
    /// under the same lock as this check.
    async fn expire(&self, deadline: Deadline, token: &CancellationToken) {
        match deadline {
            Deadline::Window => {
                let mut timers = self.timers.lock();
                if !token.is_cancelled() {
                    timers.window = None;
                    tracing::debug!("listening window closed");
                }
            }
            Deadline::AutoPause => {
                // The check and the pause in one hold of `order`: no wake
                // or stop comes between them.
                let _order = self.order.lock().await;
                // Read under `timers`, where a timer is replaced.
                if token.is_cancelled() {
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

    use jarvis_protocol::mock::MockVoiceLink;
    use jarvis_protocol::{VoiceError, VoiceInfo};

    use super::*;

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

    /// JAR-183: the HUD shows every wake, a wake in a conversation already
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
}
