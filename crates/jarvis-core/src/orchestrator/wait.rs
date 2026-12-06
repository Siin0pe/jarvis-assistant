//! The wait announcement of a turn that takes time (JAR-115): with no
//! answer text for [`SILENT_AFTER`], or as soon as a tool is called, the orb
//! shows « je m'en occupe » without a word (`turn.working`); with still no
//! answer after [`SPOKEN_AFTER`], Jarvis says it once, in a spoken notice.
//! It never speaks over an answer: once text has come, or a plan was
//! announced (« Je vais … », itself spoken), or the speech was stopped, the
//! spoken announcement is off for the turn.
//!
//! The deadlines are read from tokio's clock, which a test pauses and moves
//! by hand (`tokio::time::pause`).

use std::time::Duration;

use jarvis_protocol::Lang;
use tokio::time::Instant;

/// No answer text for this long: the silent announcement. 1.5 s, where the
/// median first word of ENF-01 is missed (decided 2026-12-05, JAR-115).
pub(super) const SILENT_AFTER: Duration = Duration::from_millis(1_500);

/// Still no answer this long after the turn started: the spoken
/// announcement, once. 6 s, twice the 90th percentile of ENF-01 (decided
/// 2026-12-05, JAR-115).
pub(super) const SPOKEN_AFTER: Duration = Duration::from_millis(6_000);

/// What a turn's wait has announced, and when the next announcement is due.
#[derive(Debug)]
pub(super) struct WaitAnnouncer {
    /// The orb shows « je m'en occupe »: `turn.working` was published and no
    /// text came since.
    working: bool,
    /// When the silent announcement is due, unless `working`: the turn's
    /// start or its last text, plus [`SILENT_AFTER`].
    silent_at: Instant,
    /// When the spoken announcement is due; `None` once said, or once it
    /// may no longer be.
    spoken_at: Option<Instant>,
}

/// An announcement whose time has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Due {
    /// `turn.working`.
    Silent,
    /// The spoken notice.
    Spoken,
}

impl WaitAnnouncer {
    /// The announcements of a turn that started at `start`.
    pub(super) fn new(start: Instant) -> Self {
        Self {
            working: false,
            silent_at: start + SILENT_AFTER,
            spoken_at: Some(start + SPOKEN_AFTER),
        }
    }

    /// The next announcement and its time, the earliest first; `None` when
    /// nothing is left to announce until the next text.
    pub(super) fn next(&self) -> Option<(Instant, Due)> {
        let silent = (!self.working).then_some((self.silent_at, Due::Silent));
        let spoken = self.spoken_at.map(|at| (at, Due::Spoken));
        match (silent, spoken) {
            (Some(silent), Some(spoken)) => Some(if spoken.0 < silent.0 { spoken } else { silent }),
            (silent, spoken) => silent.or(spoken),
        }
    }

    /// Whether the spoken announcement may still come.
    pub(super) fn spoken_pending(&self) -> bool {
        self.spoken_at.is_some()
    }

    /// `due` was announced, or skipped: it is not due any more.
    pub(super) fn done(&mut self, due: Due) {
        match due {
            Due::Silent => self.working = true,
            Due::Spoken => self.spoken_at = None,
        }
    }

    /// Answer text came at `now`: the orb leaves « je m'en occupe », the
    /// silent announcement is due again after [`SILENT_AFTER`], and the
    /// answer is never interrupted by the spoken one.
    pub(super) fn text(&mut self, now: Instant) {
        self.working = false;
        self.silent_at = now + SILENT_AFTER;
        self.spoken_at = None;
    }

    /// A tool is called: returns whether `turn.working` must be published
    /// now, which is when the orb does not show it already.
    pub(super) fn tool_called(&mut self) -> bool {
        !std::mem::replace(&mut self.working, true)
    }

    /// A plan was announced (« Je vais … », spoken, maybe a card waiting for
    /// the user): the spoken announcement is off, the turn is working.
    /// Returns whether `turn.working` must be published now.
    pub(super) fn plan_announced(&mut self) -> bool {
        self.spoken_at = None;
        self.tool_called()
    }

    /// Something Jarvis cannot see may have been said, or the user asked
    /// for silence: the spoken announcement is off for the turn.
    pub(super) fn hush(&mut self) {
        self.spoken_at = None;
    }
}

/// The spoken announcement, in the turn's language.
pub(super) fn spoken_text(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Ça prend un peu plus de temps, je m'en occupe.",
        Lang::En => "This is taking a little longer, I'm on it.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn silent_at_1_5_s_then_spoken_at_6_s_then_nothing() {
        let start = Instant::now();
        let mut wait = WaitAnnouncer::new(start);
        assert_eq!(wait.next(), Some((start + ms(1_500), Due::Silent)));
        wait.done(Due::Silent);
        assert_eq!(wait.next(), Some((start + ms(6_000), Due::Spoken)));
        wait.done(Due::Spoken);
        assert_eq!(wait.next(), None);
    }

    #[test]
    fn text_before_the_delay_moves_the_silent_one_and_drops_the_spoken_one() {
        let start = Instant::now();
        let mut wait = WaitAnnouncer::new(start);
        wait.text(start + ms(1_000));
        assert_eq!(wait.next(), Some((start + ms(2_500), Due::Silent)));
        wait.done(Due::Silent);
        assert_eq!(wait.next(), None);
    }

    #[test]
    fn a_tool_call_shows_it_at_once_and_only_once() {
        let start = Instant::now();
        let mut wait = WaitAnnouncer::new(start);
        assert!(wait.tool_called());
        assert!(!wait.tool_called());
        // Still said once if the tool takes long.
        assert_eq!(wait.next(), Some((start + ms(6_000), Due::Spoken)));
        // Text, then another tool: shown again.
        wait.text(start + ms(7_000));
        assert!(wait.tool_called());
    }

    #[test]
    fn a_plan_or_a_hush_turns_the_spoken_one_off() {
        let start = Instant::now();
        let mut wait = WaitAnnouncer::new(start);
        assert!(wait.plan_announced());
        assert_eq!(wait.next(), None);

        let mut wait = WaitAnnouncer::new(start);
        wait.hush();
        assert_eq!(wait.next(), Some((start + ms(1_500), Due::Silent)));
        wait.done(Due::Silent);
        assert_eq!(wait.next(), None);
    }
}
