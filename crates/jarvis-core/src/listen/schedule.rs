//! The listening timers' state: the window without the wake word and the
//! automatic pause (JAR-107), armed and expired by the controller.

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

#[cfg(test)]
mod tests {
    use tokio_util::sync::CancellationToken;

    use super::*;

    #[test]
    fn each_deadline_has_its_own_slot() {
        let mut timers = Timers::default();
        *timers.slot(Deadline::Window) = Some(CancellationToken::new().drop_guard());
        assert!(timers.window.is_some());
        assert!(timers.auto_pause.is_none());

        *timers.slot(Deadline::AutoPause) = Some(CancellationToken::new().drop_guard());
        assert!(timers.auto_pause.is_some());
        assert!(timers.window.is_some(), "one does not replace the other");
    }

    #[test]
    fn a_turn_or_a_speech_holds_the_automatic_pause_off() {
        let mut timers = Timers::default();
        assert!(!timers.busy());
        timers.turn_running = true;
        assert!(timers.busy());
        timers.turn_running = false;
        timers.speaking = true;
        assert!(timers.busy());
        timers.turn_running = true;
        assert!(timers.busy());
    }

    #[test]
    fn clearing_drops_the_timers_but_keeps_what_runs() {
        let mut timers = Timers {
            window: Some(CancellationToken::new().drop_guard()),
            auto_pause: Some(CancellationToken::new().drop_guard()),
            utterance_in_window: true,
            turn_running: true,
            speaking: true,
        };
        timers.clear();
        assert!(timers.window.is_none());
        assert!(timers.auto_pause.is_none());
        assert!(!timers.utterance_in_window);
        assert!(timers.turn_running && timers.speaking, "still known");
    }
}
