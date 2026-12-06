//! The listening timers' state: the window without the wake word and the
//! automatic pause (JAR-107), armed by the controller.

use tokio_util::sync::DropGuard;

/// The armed timers. `Active` only: leaving it clears them.
#[derive(Debug, Default)]
pub(super) struct Timers {
    /// Open while armed: Jarvis hears a request without the wake word.
    /// Dropping a guard cancels its timer's task.
    pub(super) window: Option<DropGuard>,
    /// Pauses the conversation when it fires (EF-28).
    pub(super) auto_pause: Option<DropGuard>,
    /// The utterance under way started inside a window: its transcript is
    /// heard even if the window closed while it was said. Utterances come
    /// one at a time, so the next start replaces it.
    pub(super) utterance_in_window: bool,
    /// A turn runs: the automatic pause waits for its end.
    pub(super) turn_running: bool,
    /// Jarvis speaks (`tts.started` without its `tts.ended` yet): the
    /// automatic pause waits for the end of the speech.
    pub(super) speaking: bool,
}

impl Timers {
    pub(super) fn slot(&mut self, deadline: Deadline) -> &mut Option<DropGuard> {
        match deadline {
            Deadline::Window => &mut self.window,
            Deadline::AutoPause => &mut self.auto_pause,
        }
    }

    /// Whether a turn or Jarvis's speech holds the automatic pause off.
    pub(super) fn busy(&self) -> bool {
        self.turn_running || self.speaking
    }

    /// Clears the window and the automatic pause; what runs (a turn, the
    /// speech) stays known.
    pub(super) fn clear(&mut self) {
        self.window = None;
        self.auto_pause = None;
        self.utterance_in_window = false;
    }
}

/// What a timer ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Deadline {
    /// The listening window without the wake word.
    Window,
    /// The conversation without an exchange (EF-28).
    AutoPause,
}
