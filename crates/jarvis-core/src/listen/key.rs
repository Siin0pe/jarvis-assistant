//! The push-to-talk key (`voice.ptt`) as the listening sees it. Held, it
//! keeps the window open, whatever ends meanwhile: an answer, the silence
//! before the first word. Released, the window stays until the voice says
//! that it sent all it heard (`voice.released`): the transcript of what was
//! said comes before, and nothing comes after.

use std::sync::atomic::Ordering;

use jarvis_protocol::{ListenState, WakeSource};

use super::ListenController;
use super::schedule::Deadline;
use super::transition::{Request, Rest};

impl ListenController {
    /// The key goes down: a wake, whose window has no end while the key is
    /// held.
    pub(crate) async fn press_key(&self) {
        {
            let _order = self.order.lock().await;
            self.timers.lock().key_held = true;
        }
        self.wake(WakeSource::Shortcut).await;
    }

    /// The key goes up: the window ends as after a wake, unless
    /// [`voice_released`](Self::voice_released) closes it first. Without a
    /// key held, nothing changes.
    pub(crate) async fn release_key(&self) {
        let _order = self.order.lock().await;
        let mut timers = self.timers.lock();
        if !std::mem::take(&mut timers.key_held) {
            return;
        }
        self.arm_exchange(&mut timers);
        if timers.window.is_some() {
            let idle = self.timeouts.lock().idle;
            self.arm(&mut timers, Deadline::Window, idle);
        }
    }

    /// The voice applied the key's release (`voice.released`): the
    /// transcript of what was said, if any, came before. In push to talk
    /// the microphone is closed from now on, so the window closes, and
    /// Jarvis goes back to rest unless a turn runs or he speaks. When the
    /// microphone listens by itself, the window goes on.
    pub(crate) async fn voice_released(&self) {
        let _order = self.order.lock().await;
        let rest = {
            let mut timers = self.timers.lock();
            // Pressed again meanwhile: this release is an older one.
            if timers.key_held || self.hands_free.load(Ordering::Acquire) {
                return;
            }
            timers.window = None;
            timers.transcript = None;
            timers.utterance = None;
            self.state() == ListenState::Active && !timers.busy()
        };
        if rest {
            self.apply_in_order(Request::Rest(Rest::KeyReleased)).await;
        }
    }
}
