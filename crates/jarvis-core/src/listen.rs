//! [`ListenController`]: the listening states IDLE, ACTIVE and PAUSED
//! (spec §6.2, §7; EF-25 to EF-27). The core owns them: the voice chain never
//! changes state by itself, it is told each new state through
//! [`VoiceLink::set_listen_state`].
//!
//! The session is not here: the orchestrator keeps it at rest and in a
//! pause, and closes it on a stop and at the conversation's end
//! ([`ListenController::session_ended`]), so this module depends on the bus
//! and the voice port only.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

use jarvis_protocol::{Event, ListenState, TurnId, VoiceLink, WakeSource};
use parking_lot::Mutex;

use crate::events::EventBus;

mod follow_up;
mod journal;
mod key;
mod partial;
mod question;
mod rest;
mod schedule;
mod timeouts;
mod timers;
mod transition;
mod utterance;

pub(crate) use follow_up::{Exchange, FLOW_CHARS, Heard};
pub use follow_up::{FollowUp, Said};
use journal::{Marks, OnSpeech, OnTranscript};
use schedule::{Deadline, Key, Opener, Timers, Utterance};
pub use timeouts::{ListenTimeouts, SESSION_END};
use transition::{Request, Rest, next};

/// Conducts the listening states (EF-25 to EF-28), from the wake word, the
/// shortcuts, the HUD's commands and the voice's direct commands, and their
/// timers.
///
/// Each new state is published as `listen.state` and sent to the voice
/// chain. A request that leaves the state as it is (a wake while active, a
/// pause at rest) publishes no state and sends nothing; a wake is still
/// published, as `listen.woke`.
///
/// At rest (`Idle`) and in a pause, only the wake word and the shortcut
/// count (EF-25). Awake (`Active`), Jarvis hears a request without the wake
/// word inside a listening window (§6.1): [`ListenTimeouts::idle`] after a
/// wake, and [`ListenTimeouts::follow_up`] after Jarvis spoke. When the
/// window ends, Jarvis goes back to rest without a word, the conversation
/// kept; an utterance started in it, or under way when a shortcut opened
/// it, is still heard. After 3 requests (`FOLLOW_UPS_WITHOUT_WAKE`) in a row heard without
/// it, an answer opens no window and Jarvis goes back to rest: a television
/// that talks in each window would start a turn in each, and Jarvis would
/// answer it without end. Each wake starts the count again. In a window an
/// answer opened, a flow of speech longer than any reply is ignored
/// ([`FollowUp::Flow`]), and the window keeps its end. Each decision on an
/// utterance is logged with its marks, never its words (`journal`). Without an
/// exchange for [`ListenTimeouts::auto_pause`], Jarvis goes back to rest
/// (EF-28); for [`ListenTimeouts::session_end`], the conversation closes as
/// `listen.stop` closes it, and the next wake opens a new one (ADR-0083);
/// neither while a turn runs or Jarvis speaks. Only a pause asked for (the
/// short intent request's `pause`, `listen.pause`, `conversation.suspend`)
/// leads to `Paused`, which keeps the
/// conversation for as long as it lasts. Only what addresses Jarvis counts
/// as an exchange: a request accepted (its turn), an answer, a card
/// answered. Speech alone holds neither the rest nor the window: a
/// television or another voice in the room talks without end, and would
/// keep a conversation awake for ever. A barge-in still cuts an answer
/// being spoken, whatever the state (EF-05).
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
    /// thread). Each timer takes it too, from checking its token to
    /// applying its change, and so does every rearm an exchange causes: an
    /// exchange and an expiry are applied one at a time, never with a
    /// window armed between the expiry's check and its `timers.clear`.
    order: tokio::sync::Mutex<()>,
    /// The listening window, the return to rest and the conversation's end.
    /// Never held with `state`, nor across a wait.
    timers: Mutex<Timers>,
    /// Told when the conversation's end came: the orchestrator waits on it
    /// to close the session ([`session_ended`](Self::session_ended)).
    session_ended: tokio::sync::Notify,
    /// The conversation's end came and its session is still to close: set
    /// by its timer under `order`, taken by the orchestrator. A wake, an
    /// exchange or a turn before it is taken clears it.
    session_due: AtomicBool,
    /// Jarvis is not awake yet (the first-launch journey runs): a wake is
    /// published and changes no state. Set by [`sleep`](Self::sleep),
    /// cleared by [`awaken`](Self::awaken).
    asleep: AtomicBool,
    /// See [`set_hands_free`](Self::set_hands_free); `true` at start.
    hands_free: AtomicBool,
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
            session_ended: tokio::sync::Notify::new(),
            session_due: AtomicBool::new(false),
            asleep: AtomicBool::new(false),
            hands_free: AtomicBool::new(true),
            me: me.clone(),
        })
    }

    /// New timers (`settings.update`), for the next one armed: one already
    /// running keeps its end.
    pub fn set_timeouts(&self, timeouts: ListenTimeouts) {
        *self.timeouts.lock() = timeouts;
    }

    /// The current state.
    #[must_use]
    pub fn state(&self) -> ListenState {
        *self.state.lock()
    }

    /// Whether Jarvis hears a request without the wake word now: awake
    /// (`Active`), inside a listening window. At rest and in a pause, a
    /// transcript is another voice in the room (EF-25).
    #[must_use]
    pub fn hears_requests(&self) -> bool {
        self.state() == ListenState::Active && self.timers.lock().window.is_some()
    }

    /// Whether a turn runs or Jarvis speaks: a sentence heard now is judged
    /// by the short intent request before it acts.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.timers.lock().busy()
    }

    /// Wakes Jarvis (EF-01): from `Idle`, goes on with the conversation
    /// kept at rest or opens one, resumes the paused one (EF-26), and opens
    /// a listening window of
    /// [`ListenTimeouts::idle`] for the first word, even when already
    /// active. Returns the new state.
    ///
    /// The wake word is read from the utterance's transcript (ADR-0080):
    /// `voice.wake` comes once that utterance ended, and the request it
    /// carried (« Jarvis, quelle heure est-il ? ») comes right after as
    /// `voice.final`, inside the window just opened. « Jarvis » said alone
    /// sends no `voice.final`, so no transcript is awaited after it.
    ///
    /// Each wake is published as `listen.woke`, after the `listen.state` it
    /// caused if any: a wake in a conversation already listening changes no
    /// state, and the HUD must still show at once that Jarvis heard its name.
    ///
    /// Asleep ([`sleep`](Self::sleep)), a wake is only published: the
    /// journey's microphone step hears the name, and Jarvis stays at rest,
    /// with no window and no conversation.
    pub async fn wake(&self, source: WakeSource) -> ListenState {
        let _order = self.order.lock().await;
        // The name heard just before the microphone was cut.
        if source == WakeSource::WakeWord && !self.hands_free.load(Ordering::Acquire) {
            return self.state();
        }
        let state = if self.asleep.load(Ordering::Acquire) {
            self.state()
        } else {
            self.apply_in_order(Request::Wake(source)).await
        };
        self.bus.publish(None, Event::ListenWoke { source });
        state
    }

    /// Jarvis is not awake yet: the first-launch journey runs. Until
    /// [`awaken`](Self::awaken), a wake opens no conversation.
    pub fn sleep(&self) {
        self.asleep.store(true, Ordering::Release);
    }

    /// The journey ended: a wake opens the listening again.
    pub fn awaken(&self) {
        self.asleep.store(false, Ordering::Release);
    }

    /// Stops listening and keeps the conversation (EF-26), for as long as
    /// the pause lasts: only the user asks for it (the short intent request's
    /// `pause`, `listen.pause`, `conversation.suspend`). At rest, nothing
    /// changes. Returns the new state.
    pub async fn pause(&self) -> ListenState {
        self.apply(Request::Pause).await
    }

    /// Stops listening (EF-27). The orchestrator closes the session. Returns
    /// the new state.
    pub async fn stop(&self) -> ListenState {
        self.apply(Request::Stop).await
    }

    /// Returns once a conversation's end came: [`ListenTimeouts::session_end`]
    /// without an exchange. Listening is stopped already; the caller closes
    /// the session if [`take_session_due`](Self::take_session_due) says it
    /// is still due. An end that came while nobody waited is kept for the
    /// next call. Cancel safe.
    pub async fn session_ended(&self) {
        self.session_ended.notified().await;
    }

    /// Whether the conversation's end is still due, and from now on no
    /// longer: a wake, an exchange or a turn since the end came keeps the
    /// conversation.
    #[must_use]
    pub fn take_session_due(&self) -> bool {
        self.session_due.swap(false, Ordering::AcqRel)
    }

    /// The voice heard speech start (`voice.speech_start`). Inside a
    /// window, the utterance will be heard whenever its transcript comes,
    /// and the window's end waits for it (22 s at most). Once the window
    /// ended while such an utterance was said, a start is the same
    /// utterance going on after a pause (the speech detector starts again
    /// inside one utterance of the recognizer): its transcript is still
    /// awaited, within the same 22 s.
    /// Awake outside a window, with no turn running and Jarvis silent, the
    /// utterance awaited ended without a transcript (a cough, a breath, his
    /// echo), since utterances come one at a time: Jarvis goes back to
    /// rest, and this speech is someone else's.
    ///
    /// Speech is not an exchange (EF-28): it may be anyone's, and a voice
    /// that talks without end (a television) would keep the conversation
    /// awake for ever. The return to rest counts from the last exchange,
    /// and a request heard holds it through its turn.
    pub async fn on_speech_start(&self) {
        let _order = self.order.lock().await;
        let state = self.state();
        let rest = {
            let now = tokio::time::Instant::now();
            let mut timers = self.timers.lock();
            let awaited = timers.transcript.is_some()
                && timers
                    .utterance
                    .is_some_and(|utterance| utterance.in_window);
            let decision = if state != ListenState::Active {
                OnSpeech::NotListening
            } else if timers.window.is_some() {
                OnSpeech::InWindow
            } else if awaited {
                OnSpeech::GoesOn
            } else if timers.busy() {
                OnSpeech::OutsideBusy
            } else {
                OnSpeech::OutsideRest
            };
            if decision != OnSpeech::GoesOn {
                timers.utterance = Some(Utterance {
                    started: now,
                    in_window: decision == OnSpeech::InWindow,
                    cut_jarvis: false,
                });
            }
            journal::speech(state, &Marks::of(&timers, now), decision);
            decision == OnSpeech::OutsideRest
        };
        if rest {
            self.apply_in_order(Request::Rest(Rest::SpeechOutside))
                .await;
        }
    }

    /// Whether the transcript that just came (`voice.final`), read as
    /// `said`, is a request: in a conversation, said inside a window, or
    /// started in one, and in a window an answer opened, not a flow of
    /// speech. Consumes the utterance. A transcript not heard while
    /// awake, with no window, no turn running and Jarvis silent, takes
    /// Jarvis back to rest: awake, he never drops a request while showing
    /// that he listens.
    ///
    /// A flow of speech in a window an answer opened is not counted, and
    /// the window keeps its end; so is a transcript with no word of a
    /// request ([`FollowUp::Empty`]), whatever opened the window. A request
    /// heard is counted: once 3 (`FOLLOW_UPS_WITHOUT_WAKE`) were heard
    /// without the wake word, the window closes at once, so a voice that
    /// talks over the answer is not heard either, and the answer opens
    /// none: Jarvis goes back to rest.
    pub async fn hears_final(&self, said: Said) -> bool {
        let _order = self.order.lock().await;
        let state = self.state();
        let (heard, rest) = {
            let active = state == ListenState::Active;
            let mut timers = self.timers.lock();
            let marks = Marks::of(&timers, tokio::time::Instant::now());
            let utterance = timers.utterance.take();
            let started_in_window = utterance.is_some_and(|utterance| utterance.in_window);
            let cut_jarvis = utterance.is_some_and(|utterance| utterance.cut_jarvis);
            // The transcript awaited past the window came.
            timers.transcript = None;
            let in_window = active && (timers.window.is_some() || started_in_window);
            let follow_up = self.timeouts.lock().follow_up;
            let elsewhere = in_window && timers.ignores(&said, cut_jarvis, follow_up);
            let heard = in_window && !elsewhere;
            let mut decision = if heard {
                OnTranscript::Heard
            } else if elsewhere {
                OnTranscript::Ignored
            } else {
                OnTranscript::Outside
            };
            if heard {
                timers.heard_since_wake = timers.heard_since_wake.saturating_add(1);
                // A command over a card leaves its window for the answer:
                // « merci » is none.
                let to_a_card =
                    timers.opened_by == Opener::Question && said.follow_up == FollowUp::Command;
                if !timers.follows_up() && timers.key == Key::Up && !to_a_card {
                    timers.window = None;
                    decision = OnTranscript::HeardLast;
                }
            }
            journal::transcript(state, &marks, &said, decision);
            let rest = active && !heard && timers.window.is_none() && !timers.busy();
            (heard, rest)
        };
        if rest {
            self.apply_in_order(Request::Rest(Rest::TranscriptOutside))
                .await;
        }
        heard
    }

    /// Consumes the utterance's transcript without counting it as a request:
    /// the short intent request judged it as nothing, a stop or a pause.
    pub(crate) async fn forget_transcript(&self, said: Said) {
        let _order = self.order.lock().await;
        let state = self.state();
        let mut timers = self.timers.lock();
        let marks = Marks::of(&timers, tokio::time::Instant::now());
        timers.utterance = None;
        timers.transcript = None;
        journal::transcript(state, &marks, &said, OnTranscript::Ignored);
    }

    /// An exchange that is not a turn happened now (a card answered by
    /// voice, an answer said again): awake, the minute (EF-28) starts
    /// again, and out of a pause the conversation's end too.
    pub async fn on_activity(&self) {
        let _order = self.order.lock().await;
        let mut timers = self.timers.lock();
        self.arm_exchange(&mut timers);
    }

    /// Turn `turn_id` started (a request, an exchange): the return to rest and
    /// the conversation's end wait for its end, however long its tools take.
    pub async fn on_turn_started(&self, turn_id: TurnId) {
        let _order = self.order.lock().await;
        let mut timers = self.timers.lock();
        timers.running_turn = Some(turn_id);
        self.hold(&mut timers);
    }

    /// Turn `turn_id` ended: its answer is an exchange, and in a conversation a
    /// follow-up window of [`ListenTimeouts::follow_up`] opens, so an answer
    /// only shown (the voice off) gets one too. A spoken answer opens it again
    /// from the end of its speech. A late end for an earlier turn is ignored,
    /// so it never makes the controller think the running turn ended.
    pub async fn on_turn_ended(&self, turn_id: &TurnId) {
        let _order = self.order.lock().await;
        {
            let mut timers = self.timers.lock();
            if timers.running_turn.as_ref() != Some(turn_id) {
                return;
            }
            timers.running_turn = None;
        }
        self.answered_in_order().await;
    }

    /// Jarvis started speaking (`tts.started`): the return to rest and the
    /// conversation's end wait for the end of the speech.
    pub async fn on_tts_started(&self) {
        let _order = self.order.lock().await;
        let mut timers = self.timers.lock();
        timers.speaking = true;
        timers.speech_cut = false;
        self.hold(&mut timers);
    }

    /// A turn or Jarvis's speech started: the timers that wait for its end
    /// are cleared, and a conversation's end not yet applied is dropped.
    fn hold(&self, timers: &mut Timers) {
        timers.auto_pause = None;
        timers.session_end = None;
        self.session_due.store(false, Ordering::Release);
    }

    /// Jarvis finished speaking (`tts.ended`: an answer, a reminder): an
    /// exchange, and in a conversation a follow-up window of
    /// [`ListenTimeouts::follow_up`] opens, unless `listen.wake` cut this
    /// speech.
    pub async fn on_answer_spoken(&self) {
        let _order = self.order.lock().await;
        let cut = {
            let mut timers = self.timers.lock();
            timers.speaking = false;
            std::mem::take(&mut timers.speech_cut)
        };
        if cut {
            self.cut_spoken_in_order().await;
        } else {
            self.answered_in_order().await;
        }
    }

    /// An answer came (a turn's, or a command's confirmation), an exchange:
    /// out of a pause, the conversation's end counts again; awake, the
    /// minute (EF-28) starts again and the follow-up window opens, unless
    /// 3 requests (`FOLLOW_UPS_WITHOUT_WAKE`) were heard without the wake
    /// word since the last wake: then Jarvis goes back to rest, once no
    /// turn runs and he no longer speaks.
    pub(crate) async fn answered(&self) {
        let _order = self.order.lock().await;
        self.answered_in_order().await;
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
            let (turn_running, speaking) = {
                let timers = self.timers.lock();
                (timers.turn_running(), timers.speaking)
            };
            tracing::info!(
                from = ?before,
                to = ?after,
                ?request,
                turn_running,
                speaking,
                "listening state changed"
            );
            self.bus.publish(None, Event::ListenState { state: after });
        } else if let Request::Wake(source) = request {
            tracing::info!(?source, "woken while listening, window opened again");
        }
        let mut timers = self.timers.lock();
        if after != ListenState::Active {
            timers.clear();
        }
        match (request, after) {
            // A pause keeps the conversation for as long as it lasts.
            (Request::Pause, ListenState::Paused) => {
                timers.session_end = None;
                self.session_due.store(false, Ordering::Release);
            }
            (Request::Stop, _) => timers.session_end = None,
            (Request::Wake(source), _) => {
                timers.heard_since_wake = 0;
                timers.opened_by = Opener::Wake;
                let idle = self.timeouts.lock().idle;
                self.arm(&mut timers, Deadline::Window, idle);
                Self::wake_during_speech(&mut timers, source);
                self.arm_exchange(&mut timers);
            }
            _ => {}
        }
        after
    }
}

#[cfg(test)]
mod tests;
