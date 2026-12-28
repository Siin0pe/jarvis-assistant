//! The partial transcript of a request: relayed only inside a listening
//! window the user opened, or a speech that cuts Jarvis. It is never logged
//! nor kept.

use jarvis_protocol::{Event, ListenState};

use super::ListenController;
use super::follow_up::FollowUp;
use super::schedule::{Key, Opener};

impl ListenController {
    /// Relays a partial transcript as `listen.partial`. An empty text is
    /// always relayed; any other is published only inside a listening
    /// window opened by a call or a shortcut, with the key held or a speech
    /// that cut Jarvis, and never for sounds alone. Nothing is kept.
    pub fn partial(&self, text: String) {
        if !text.is_empty() && !self.hears_partial(&text) {
            return;
        }
        self.bus.publish(None, Event::ListenPartial { text });
    }

    /// Whether a partial text may be shown now, read without the order lock.
    fn hears_partial(&self, text: &str) -> bool {
        if self.state() != ListenState::Active {
            return false;
        }
        let timers = self.timers.lock();
        let in_window = timers.window.is_some()
            || timers
                .utterance
                .is_some_and(|utterance| utterance.in_window);
        if !in_window {
            return false;
        }
        let opened = timers.opened_by == Opener::Wake
            || timers.key != Key::Up
            || timers
                .utterance
                .is_some_and(|utterance| utterance.cut_jarvis);
        opened && FollowUp::read(text, None) != FollowUp::Empty
    }
}
