//! [`ListenController`]: the listening states IDLE, ACTIVE and PAUSED
//! (spec §6.2, §7; EF-25 to EF-27). The core owns them: the voice chain never
//! changes state by itself, it is told each new state through
//! [`VoiceLink::set_listen_state`].
//!
//! The session is not here: the orchestrator keeps it on a pause and closes
//! it on a stop, so this module depends on the bus and the voice port only.

use std::sync::{Arc, Weak};

use jarvis_protocol::{Event, ListenState, VoiceLink, WakeSource};
use parking_lot::Mutex;

use crate::events::EventBus;

mod schedule;
mod timeouts;
mod timers;
mod transition;

use schedule::{Deadline, Timers};
pub use timeouts::ListenTimeouts;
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
/// conversation stays open, but « Jarvis » must be said again. After
/// 3 requests (`FOLLOW_UPS_WITHOUT_WAKE`) in a row heard without it, an
/// answer opens no window: a television that talks in each window started
/// a turn in each, and Jarvis answered it without end (JAR-240). Each wake
/// starts the count again. Without an
/// exchange for [`ListenTimeouts::auto_pause`], the conversation pauses
/// (EF-28); never while a turn runs or Jarvis speaks. Only what addresses
/// Jarvis counts as an exchange: a request accepted (its turn), an answer,
/// a card answered. Speech alone holds neither the pause nor the window: a
/// television or another voice in the room talks without end, and kept a
/// conversation from ever pausing (JAR-236). A barge-in still cuts an
/// answer being spoken, whatever the state (EF-05).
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
    /// thread). The automatic pause takes it too, from checking its timer to
    /// applying the pause, and so does every rearm an exchange causes
    /// (JAR-224): an exchange and the pause are applied one at a time, never
    /// with a window armed between the pause's check and its `timers.clear`.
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
    /// unless the automatic pause came meanwhile. Outside, it is someone
    /// else.
    ///
    /// Speech is not an exchange (EF-28): it may be anyone's, and a voice
    /// that talks without end (a television) kept the conversation from
    /// ever pausing (JAR-236). The pause counts from the last exchange, and
    /// a request heard holds it through its turn.
    pub fn on_speech_start(&self) {
        let active = self.state() == ListenState::Active;
        let mut timers = self.timers.lock();
        timers.utterance_in_window = active && timers.window.is_some();
    }

    /// Whether the transcript that just came (`voice.final`) is a request:
    /// in a conversation, said inside a window, or started in one. Consumes
    /// the utterance.
    ///
    /// A request heard is counted: once 3 (`FOLLOW_UPS_WITHOUT_WAKE`) were
    /// heard without the wake word, the window closes at once, so a voice
    /// that talks over the answer is not heard either, and the answer opens
    /// none (JAR-240).
    pub fn hears_final(&self) -> bool {
        let active = self.state() == ListenState::Active;
        let mut timers = self.timers.lock();
        let heard = active && (timers.window.is_some() || timers.utterance_in_window);
        timers.utterance_in_window = false;
        if heard {
            timers.heard_since_wake = timers.heard_since_wake.saturating_add(1);
            if !timers.follows_up() {
                timers.window = None;
                tracing::debug!("requests in a row without the wake word, window closed");
            }
        }
        heard
    }

    /// An exchange that is not a turn happened now (a card answered by
    /// voice, an answer said again): in a conversation, the minute (EF-28)
    /// starts again.
    pub async fn on_activity(&self) {
        let _order = self.order.lock().await;
        if self.state() == ListenState::Active {
            let mut timers = self.timers.lock();
            self.arm_auto_pause(&mut timers);
        }
    }

    /// A turn started (a request, an exchange): the automatic pause waits
    /// for its end, however long its tools take.
    pub async fn on_turn_started(&self) {
        let _order = self.order.lock().await;
        let mut timers = self.timers.lock();
        timers.turn_running = true;
        timers.auto_pause = None;
    }

    /// The turn ended: its answer is an exchange, and in a conversation a
    /// follow-up window of [`ListenTimeouts::follow_up`] opens, so an
    /// answer only shown (the voice off) gets one too. A spoken answer
    /// opens it again from the end of its speech.
    pub async fn on_turn_ended(&self) {
        let _order = self.order.lock().await;
        self.timers.lock().turn_running = false;
        self.answered_in_order();
    }

    /// Jarvis started speaking (`tts.started`): the automatic pause waits
    /// for the end of the speech.
    pub async fn on_tts_started(&self) {
        let _order = self.order.lock().await;
        let mut timers = self.timers.lock();
        timers.speaking = true;
        timers.auto_pause = None;
    }

    /// Jarvis finished speaking (`tts.ended`: an answer, a reminder): an
    /// exchange, and in a conversation a follow-up window of
    /// [`ListenTimeouts::follow_up`] opens.
    pub async fn on_answer_spoken(&self) {
        let _order = self.order.lock().await;
        self.timers.lock().speaking = false;
        self.answered_in_order();
    }

    /// An answer came (a turn's, or a command's confirmation), an exchange:
    /// in a conversation, the minute (EF-28) starts again and the follow-up
    /// window opens, unless 3 requests (`FOLLOW_UPS_WITHOUT_WAKE`) were heard
    /// without the wake word since the last wake.
    pub(crate) async fn answered(&self) {
        let _order = self.order.lock().await;
        self.answered_in_order();
    }

    /// [`answered`](Self::answered), with `order` held by the caller.
    fn answered_in_order(&self) {
        if self.state() == ListenState::Active {
            let mut timers = self.timers.lock();
            self.arm_auto_pause(&mut timers);
            if timers.follows_up() {
                self.arm(
                    &mut timers,
                    Deadline::Window,
                    self.timeouts.lock().follow_up,
                );
            }
        }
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
            timers.heard_since_wake = 0;
            self.arm(&mut timers, Deadline::Window, self.timeouts.lock().idle);
            self.arm_auto_pause(&mut timers);
        }
        after
    }
}

#[cfg(test)]
mod tests;
