//! The push-to-talk key (`voice.ptt`) as the listening sees it. Held, it
//! keeps the window open, whatever ends meanwhile: an answer, the silence
//! before the first word. Released, the window stays until the voice says
//! that it sent all it heard (`voice.released`): the transcript of what was
//! said comes before, and nothing comes after.

use std::sync::atomic::Ordering;

use jarvis_protocol::{ListenState, WakeSource};

use super::ListenController;
use super::schedule::{Deadline, Key};
use super::transition::{Request, Rest};

impl ListenController {
    /// The key goes down: a wake, whose window has no end while the key is
    /// held. Returns the number of the press.
    pub(crate) async fn press_key(&self) -> u32 {
        let press = {
            let _order = self.order.lock().await;
            let mut timers = self.timers.lock();
            timers.key = Key::Held;
            timers.presses = timers.presses.wrapping_add(1);
            timers.presses
        };
        self.wake(WakeSource::Shortcut).await;
        press
    }

    /// The key goes up: the window ends as after a wake, unless
    /// [`voice_released`](Self::voice_released) closes it first. Without a
    /// key held, nothing changes. Returns the number of the last press.
    pub(crate) async fn release_key(&self) -> u32 {
        let _order = self.order.lock().await;
        let mut timers = self.timers.lock();
        if timers.key == Key::Held {
            timers.key = if timers.window.is_some() {
                Key::Released
            } else {
                Key::Up
            };
            self.arm_exchange(&mut timers);
            if timers.window.is_some() {
                let idle = self.timeouts.lock().idle;
                self.arm(&mut timers, Deadline::Window, idle);
            }
        }
        timers.presses
    }

    /// The voice applied the release of `press` (`voice.released`): the
    /// transcript of what was said, if any, came before. In push to talk
    /// the microphone is closed from now on, so the window closes, and
    /// Jarvis goes back to rest unless a turn runs or he speaks. When the
    /// microphone listens by itself, the window goes on. The release of an
    /// older press changes nothing: a newer one owns the window.
    pub(crate) async fn voice_released(&self, press: u32) {
        let _order = self.order.lock().await;
        let rest = {
            let mut timers = self.timers.lock();
            if press != timers.presses || timers.key == Key::Held {
                return;
            }
            timers.key_settled();
            if self.hands_free.load(Ordering::Acquire) {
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
