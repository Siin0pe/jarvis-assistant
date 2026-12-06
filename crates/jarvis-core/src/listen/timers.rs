//! The listening timers' state: the window without the wake word and the
//! automatic pause (JAR-107), armed by the controller.

use tokio_util::sync::DropGuard;

/// The armed timers. `Active` only: leaving it clears them.
#[derive(Debug, Default)]
pub(super) struct Timers {
    /// Generations handed out: a timer that fired once replaced is told
    /// from the one in place.
    pub(super) armed: u64,
    /// Open while armed: Jarvis hears a request without the wake word.
    pub(super) window: Option<Armed>,
    /// Pauses the conversation when it fires (EF-28).
    pub(super) auto_pause: Option<Armed>,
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
    pub(super) fn slot(&mut self, deadline: Deadline) -> &mut Option<Armed> {
        match deadline {
            Deadline::Window => &mut self.window,
            Deadline::AutoPause => &mut self.auto_pause,
        }
    }

    /// Whether `generation` is the timer in place for `deadline`.
    pub(super) fn is_current(&mut self, deadline: Deadline, generation: u64) -> bool {
        self.slot(deadline)
            .as_ref()
            .is_some_and(|armed| armed.generation == generation)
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

/// A timer in place. Dropping it cancels its task.
#[derive(Debug)]
pub(super) struct Armed {
    pub(super) generation: u64,
    _cancel: DropGuard,
}

impl Armed {
    /// Timer `generation`, whose task `cancel` stops.
    pub(super) fn new(generation: u64, cancel: DropGuard) -> Self {
        Self {
            generation,
            _cancel: cancel,
        }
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
