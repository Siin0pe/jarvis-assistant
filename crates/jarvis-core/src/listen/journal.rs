//! The listening's decision journal: one `INFO` line per decision on an
//! utterance (a speech start, a transcript, a wake during an utterance), so
//! a case seen on the user's machine reads in the log without guessing. A
//! line gives the state, the window (what opened it, open or not), where
//! the utterance started against the window's bounds, in milliseconds, and
//! for a transcript its length and its reading. Never a word of what was
//! said (ENF-10).

use jarvis_protocol::ListenState;
use tokio::time::Instant;

use super::follow_up::Said;
use super::schedule::{Opener, Timers};

/// Where an utterance and the last window stand, read when a decision is
/// taken: the fields of a journal line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Marks {
    /// What opened the last window.
    pub(super) window: Opener,
    /// Whether that window is open now.
    pub(super) open: bool,
    /// How long ago the last window opened.
    pub(super) opened_ago_ms: Option<i64>,
    /// How long until the last window's end: negative when it ended.
    pub(super) ends_in_ms: Option<i64>,
    /// From the window's opening to the utterance's start: negative when
    /// the utterance started before the window opened.
    pub(super) speech_after_open_ms: Option<i64>,
    /// From the utterance's start to the window's end: negative when the
    /// utterance started after the window ended.
    pub(super) speech_before_end_ms: Option<i64>,
    /// Whether the utterance counts as started in a window.
    pub(super) in_window: Option<bool>,
    /// Whether the utterance cut Jarvis's voice.
    pub(super) cut_jarvis: Option<bool>,
    /// Requests heard without « Jarvis » since the last wake.
    pub(super) heard_since_wake: u8,
}

impl Marks {
    /// The marks of `timers` at `now`.
    pub(super) fn of(timers: &Timers, now: Instant) -> Self {
        let bounds = timers.bounds;
        let started = timers.utterance.map(|utterance| utterance.started);
        Self {
            window: timers.opened_by,
            open: timers.window.is_some(),
            opened_ago_ms: bounds.map(|bounds| signed_ms(now, bounds.opened)),
            ends_in_ms: bounds.map(|bounds| signed_ms(bounds.ends, now)),
            speech_after_open_ms: bounds
                .zip(started)
                .map(|(bounds, started)| signed_ms(started, bounds.opened)),
            speech_before_end_ms: bounds
                .zip(started)
                .map(|(bounds, started)| signed_ms(bounds.ends, started)),
            in_window: timers.utterance.map(|utterance| utterance.in_window),
            cut_jarvis: timers.utterance.map(|utterance| utterance.cut_jarvis),
            heard_since_wake: timers.heard_since_wake,
        }
    }
}

/// What the listening made of a speech start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OnSpeech {
    /// Inside a window: its transcript is heard whenever it comes.
    InWindow,
    /// The window ended during an utterance whose transcript is awaited:
    /// the same utterance goes on after a pause.
    GoesOn,
    /// Outside a window while a turn runs or Jarvis speaks: not heard,
    /// awake.
    OutsideBusy,
    /// Outside a window, nothing running: back to rest.
    OutsideRest,
    /// At rest or in a pause: not heard.
    NotListening,
}

/// What the listening made of a transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OnTranscript {
    /// A request: its turn starts.
    Heard,
    /// A request that reached the bound of requests without « Jarvis »:
    /// heard, and the window closed.
    HeardLast,
    /// The rest of the request that runs: heard, and not counted.
    Rest,
    /// Said in a window, ignored by its reading ([`FollowUp`](super::FollowUp)).
    Ignored,
    /// Not said in a window.
    Outside,
}

/// Logs a speech start's decision.
pub(super) fn speech(state: ListenState, marks: &Marks, decision: OnSpeech) {
    tracing::info!(
        ?decision,
        ?state,
        window = ?marks.window,
        open = marks.open,
        opened_ago_ms = marks.opened_ago_ms,
        ends_in_ms = marks.ends_in_ms,
        transcripts_without_wake = marks.heard_since_wake,
        "listening decision on a speech start"
    );
}

/// Logs a transcript's decision: `said` gives its length and reading.
pub(super) fn transcript(state: ListenState, marks: &Marks, said: &Said, decision: OnTranscript) {
    tracing::info!(
        ?decision,
        ?state,
        window = ?marks.window,
        open = marks.open,
        opened_ago_ms = marks.opened_ago_ms,
        ends_in_ms = marks.ends_in_ms,
        speech_after_open_ms = marks.speech_after_open_ms,
        speech_before_end_ms = marks.speech_before_end_ms,
        in_window = marks.in_window,
        cut_jarvis = marks.cut_jarvis,
        words = said.words,
        chars = said.chars,
        follow_up = ?said.follow_up,
        transcripts_without_wake = marks.heard_since_wake,
        "listening decision on a transcript"
    );
}

/// Logs a wake that came during an utterance, and whether that utterance
/// counts as said in the window it opened.
pub(super) fn wake_during_speech(marks: &Marks, counted: bool) {
    tracing::info!(
        counted,
        speech_after_open_ms = marks.speech_after_open_ms,
        "listening decision on a wake during an utterance"
    );
}

/// Logs a barge-in on the utterance under way.
pub(super) fn barge_in(marks: &Marks) {
    tracing::info!(
        window = ?marks.window,
        open = marks.open,
        speech_after_open_ms = marks.speech_after_open_ms,
        utterance = marks.in_window.is_some(),
        "listening decision on a barge-in: the utterance is said to Jarvis"
    );
}

/// Logs a stop heard over a turn that runs, Jarvis silent.
pub(super) fn stop_heard(marks: &Marks) {
    tracing::info!(
        window = ?marks.window,
        open = marks.open,
        speech_after_open_ms = marks.speech_after_open_ms,
        "listening decision on a stop: its transcript is awaited"
    );
}

/// Logs a window's end, and what decides after it.
pub(super) fn window_end(marks: &Marks, then: &'static str) {
    tracing::info!(
        window = ?marks.window,
        speech_before_end_ms = marks.speech_before_end_ms,
        in_window = marks.in_window,
        transcripts_without_wake = marks.heard_since_wake,
        then,
        "listening window ended"
    );
}

/// `a - b` in milliseconds, negative when `a` is before `b`.
fn signed_ms(a: Instant, b: Instant) -> i64 {
    match a.checked_duration_since(b) {
        Some(after) => i64::try_from(after.as_millis()).unwrap_or(i64::MAX),
        None => i64::try_from(b.duration_since(a).as_millis()).map_or(i64::MIN, |ms| -ms),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Instant, signed_ms};

    #[test]
    fn a_gap_is_signed_in_milliseconds() {
        let now = Instant::now();
        let later = now + Duration::from_millis(1_250);
        assert_eq!(signed_ms(later, now), 1_250);
        assert_eq!(signed_ms(now, later), -1_250);
        assert_eq!(signed_ms(now, now), 0);
    }
}
