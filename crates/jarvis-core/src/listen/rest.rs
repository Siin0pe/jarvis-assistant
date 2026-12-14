//! The returns to rest no timer makes: the user closes the window, or a
//! request is handled and nothing is left to hold the listening. Awake,
//! Jarvis always has a window, a transcript awaited, a turn or his own
//! speech: without one of them nothing would end the listening but the
//! automatic pause, a minute later, while the HUD shows that he listens.

use jarvis_protocol::ListenState;

use super::ListenController;
use super::transition::{Request, Rest};

impl ListenController {
    /// Closes the listening window (« merci », « c'est bon »): Jarvis goes
    /// back to rest, the conversation kept, and the next request needs
    /// « Jarvis ». A turn still running or an answer being spoken keeps him
    /// awake until its end, which opens a window again.
    pub async fn close_window(&self) {
        let _order = self.order.lock().await;
        let rest = {
            let mut timers = self.timers.lock();
            timers.window = None;
            timers.transcript = None;
            timers.utterance = None;
            !timers.busy()
        };
        if rest {
            self.apply_in_order(Request::Rest(Rest::WindowClosed)).await;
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
}
