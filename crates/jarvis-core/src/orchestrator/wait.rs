//! The wait of a turn that takes time: with no answer text for
//! [`SILENT_AFTER`], or as soon as a tool is called, the orb shows that the
//! turn is working, without a word (`turn.working`). A slow tool's call says
//! its own sentence once per turn (ADR-0108), never over an answer: once text
//! has come, or a plan asked for confirmation, or the speech was stopped, it
//! is off for the turn.
//!
//! The deadline is read from tokio's clock, which a test pauses and moves
//! by hand (`tokio::time::pause`).

use std::time::Duration;

use tokio::time::Instant;

/// No answer text for this long: the silent announcement. 1.5 s, where the
/// median first word of ENF-01 is missed.
pub(super) const SILENT_AFTER: Duration = Duration::from_millis(1_500);

/// What a turn's wait has announced, and when the next announcement is due.
#[derive(Debug)]
pub(super) struct WaitAnnouncer {
    /// The orb shows the turn working: `turn.working` was published and no
    /// text came since.
    working: bool,
    /// When the silent announcement is due, unless `working`: the turn's
    /// start or its last text, plus [`SILENT_AFTER`].
    silent_at: Instant,
    /// Whether a slow tool's sentence may still be said; `false` once said,
    /// or once it may no longer be.
    may_speak: bool,
}

impl WaitAnnouncer {
    /// The announcements of a turn that started at `start`.
    pub(super) fn new(start: Instant) -> Self {
        Self {
            working: false,
            silent_at: start + SILENT_AFTER,
            may_speak: true,
        }
    }

    /// When the silent announcement is due; `None` while the orb shows it,
    /// until the next text.
    pub(super) fn due(&self) -> Option<Instant> {
        (!self.working).then_some(self.silent_at)
    }

    /// Answer text came at `now`: the orb stops showing the turn working, the
    /// silent announcement is due again after [`SILENT_AFTER`], and the
    /// answer is never interrupted by a slow tool's sentence.
    pub(super) fn text(&mut self, now: Instant) {
        self.working = false;
        self.silent_at = now + SILENT_AFTER;
        self.may_speak = false;
    }

    /// The turn is working: the silent deadline came, or a tool is called.
    /// Returns whether `turn.working` must be published now, which is when
    /// the orb does not show it already.
    pub(super) fn working(&mut self) -> bool {
        !std::mem::replace(&mut self.working, true)
    }

    /// Something Jarvis cannot see may have been said, a card asks, or the
    /// user asked for silence: a slow tool's sentence is off for the turn.
    pub(super) fn hush(&mut self) {
        self.may_speak = false;
    }

    /// A slow tool's sentence is said now: returns whether it was still to
    /// say, and turns it off.
    pub(super) fn speak_now(&mut self) -> bool {
        std::mem::replace(&mut self.may_speak, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn working_at_1_5_s_then_nothing_more_due() {
        let start = Instant::now();
        let mut wait = WaitAnnouncer::new(start);
        assert_eq!(wait.due(), Some(start + ms(1_500)));
        assert!(wait.working());
        assert_eq!(wait.due(), None);
    }

    #[test]
    fn text_before_the_delay_moves_it_and_turns_the_sentence_off() {
        let start = Instant::now();
        let mut wait = WaitAnnouncer::new(start);
        wait.text(start + ms(1_000));
        assert_eq!(wait.due(), Some(start + ms(2_500)));
        assert!(!wait.speak_now());
    }

    #[test]
    fn a_tool_call_shows_it_at_once_and_only_once() {
        let start = Instant::now();
        let mut wait = WaitAnnouncer::new(start);
        assert!(wait.working());
        assert!(!wait.working());
        // Text, then another tool: shown again.
        wait.text(start + ms(7_000));
        assert!(wait.working());
    }

    #[test]
    fn a_sentence_is_said_once_and_never_after_a_hush() {
        let start = Instant::now();
        let mut wait = WaitAnnouncer::new(start);
        assert!(wait.speak_now());
        assert!(!wait.speak_now());

        let mut wait = WaitAnnouncer::new(start);
        wait.hush();
        assert!(!wait.speak_now());
    }
}
