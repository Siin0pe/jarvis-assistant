//! Counting a request heard, against the bound of requests without
//! « Jarvis ».

use super::follow_up::{FollowUp, Said};
use super::journal::OnTranscript;
use super::schedule::{Key, Opener, Timers};

/// Counts the request `said` as heard: past the bound of requests without
/// « Jarvis », the window closes at once. A free function: as a method of
/// [`Timers`], the timers and the journal would import each other.
pub(super) fn heard(timers: &mut Timers, said: &Said) -> OnTranscript {
    timers.heard_since_wake = timers.heard_since_wake.saturating_add(1);
    // A command over a card leaves its window for the answer: a « oui » that
    // decides nothing is none.
    let to_a_card = timers.opened_by == Opener::Question && said.follow_up == FollowUp::Command;
    if !timers.follows_up() && timers.key == Key::Up && !to_a_card {
        timers.window = None;
        OnTranscript::HeardLast
    } else {
        OnTranscript::Heard
    }
}
