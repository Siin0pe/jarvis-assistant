//! Counting a request heard, against the bound of requests without
//! « Jarvis ».

use super::follow_up::{FollowUp, Said};
use super::journal::OnTranscript;
use super::schedule::{Key, Opener, Timers};

impl Timers {
    /// Counts the request `said` as heard: past the bound of requests without
    /// « Jarvis », the window closes at once.
    pub(super) fn count_heard(&mut self, said: &Said) -> OnTranscript {
        self.heard_since_wake = self.heard_since_wake.saturating_add(1);
        // A command over a card leaves its window for the answer: a « oui »
        // that decides nothing is none.
        let to_a_card = self.opened_by == Opener::Question && said.follow_up == FollowUp::Command;
        if !self.follows_up() && self.key == Key::Up && !to_a_card {
            self.window = None;
            OnTranscript::HeardLast
        } else {
            OnTranscript::Heard
        }
    }
}
