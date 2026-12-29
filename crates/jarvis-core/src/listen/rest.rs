//! The returns to rest no timer makes: the user closes the window, or a
//! request is handled and nothing is left to hold the listening. Awake,
//! Jarvis always has a window, a transcript awaited, a turn or his own
//! speech: without one of them nothing would end the listening but the
//! automatic pause, a minute later, while the HUD shows that he listens.

use std::sync::atomic::Ordering;

use jarvis_protocol::ListenState;

use super::ListenController;
use super::schedule::{Deadline, Key, Opener, TRANSCRIPT_WAIT};
use super::transition::{Request, Rest};

impl ListenController {
    /// [`answered`](Self::answered), with `order` held by the caller.
    ///
    /// The window the push-to-talk key opened stays as it is, until the
    /// voice has sent what was said with it: a request said over the answer
    /// ends the turn before its transcript comes. Out of the hands-free
    /// listening, no window follows the answer.
    pub(super) async fn answered_in_order(&self) {
        let rest = {
            let mut timers = self.timers.lock();
            self.arm_exchange(&mut timers);
            if self.state() != ListenState::Active || timers.key != Key::Up {
                return;
            }
            if timers.follows_up() && self.hands_free.load(Ordering::Acquire) {
                let follow_up = self.timeouts.lock().follow_up;
                self.arm(&mut timers, Deadline::Window, follow_up);
                timers.opened_by = Opener::Answer;
                false
            } else {
                // A stop's transcript may still be to come.
                !timers.busy() && timers.transcript.is_none()
            }
        };
        if rest {
            self.apply_in_order(Request::Rest(Rest::NoFollowUp)).await;
        }
    }

    /// Closes the listening window (« merci », « c'est bon »): Jarvis goes
    /// back to rest, the conversation kept, and the next request needs
    /// « Jarvis ». A turn still running or an answer being spoken keeps him
    /// awake until its end, which opens a window again. While the
    /// push-to-talk key is held, the window stays: its release closes it.
    pub async fn close_window(&self) {
        let _order = self.order.lock().await;
        let rest = {
            let mut timers = self.timers.lock();
            if timers.key == Key::Held {
                return;
            }
            timers.key_settled();
            timers.window = None;
            timers.transcript = None;
            timers.utterance = None;
            !timers.busy()
        };
        if rest {
            self.apply_in_order(Request::Rest(Rest::WindowClosed)).await;
        }
    }

    /// Whether the microphone listens by itself (`voice.mode`): cut, or
    /// in push to talk, it hears nothing in a window. The open one closes
    /// at once, the conversation kept and the turn that runs going on, and
    /// an answer opens none, so the HUD never shows Jarvis listening while
    /// the microphone is closed. The window of a key still held stays: the
    /// microphone hears it.
    pub(crate) async fn set_hands_free(&self, hands_free: bool) {
        let _order = self.order.lock().await;
        self.hands_free.store(hands_free, Ordering::Release);
        let held = self.timers.lock().key == Key::Held;
        if !hands_free && !held {
            self.apply_in_order(Request::Rest(Rest::MicrophoneClosed))
                .await;
        }
    }

    /// A transcript was handled (its turn started, a direct command ran, or
    /// it was ignored): awake with no window, no transcript awaited, no
    /// turn running and Jarvis silent, nothing would end the listening, so
    /// Jarvis goes back to rest. The last request without « Jarvis » closes
    /// the window as it is heard; a « stop » read once Jarvis is already
    /// silent starts no turn and no speech after it.
    pub async fn settle(&self) {
        let _order = self.order.lock().await;
        let rest = {
            let timers = self.timers.lock();
            self.state() == ListenState::Active
                && timers.window.is_none()
                && timers.transcript.is_none()
                && !timers.busy()
        };
        if rest {
            self.apply_in_order(Request::Rest(Rest::NothingHolds)).await;
        }
    }

    /// Whether Jarvis speaks now, marking that speech as cut so its late
    /// `tts.ended` does not reopen a follow-up window over the one
    /// `listen.wake` opens. Takes only the synchronous timers lock, never
    /// `order`, so silencing never waits for a listening transition.
    #[must_use]
    pub(crate) fn cut_speech(&self) -> bool {
        let mut timers = self.timers.lock();
        if !timers.speaking {
            return false;
        }
        timers.speech_cut = true;
        true
    }

    /// A speech cut by `listen.wake` ended (`tts.ended`): arms the exchange
    /// timers without reopening an `Opener::Answer` follow-up window over
    /// the wake window, and returns to rest (or awaits an utterance started
    /// in the window) when nothing holds listening any more.
    pub(super) async fn cut_spoken_in_order(&self) {
        {
            let mut timers = self.timers.lock();
            self.arm_exchange(&mut timers);
            let unheld = self.state() == ListenState::Active
                && timers.window.is_none()
                && timers.transcript.is_none()
                && !timers.busy()
                && timers.key != Key::Held;
            if !unheld {
                return;
            }
            if timers.utterance.is_some_and(|u| u.in_window) {
                self.arm(&mut timers, Deadline::Transcript, TRANSCRIPT_WAIT);
                return;
            }
        }
        self.apply_in_order(Request::Rest(Rest::NothingHolds)).await;
    }
}
