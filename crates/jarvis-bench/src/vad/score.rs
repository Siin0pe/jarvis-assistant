//! A detector's [`Timeline`] against the reference: when it heard each
//! utterance start and end, what it missed, and what it heard in noise.

use serde::{Deserialize, Serialize};

use super::timeline::{Segment, Timeline};
use crate::metrics::latency::DelayStats;

/// How long before an utterance's reference start a detection still counts
/// as its start, in seconds: a breath, or the reference's own margin
/// (30 ms in the synthetic corpus).
pub const EARLY_START: f64 = 0.3;

/// How long after an utterance's reference end a detection still counts as
/// hearing it, in seconds: a short utterance (« oui ») can end before the
/// detector's shortest speech is reached.
pub const LATE_START: f64 = 0.5;

/// Speech start and end, by utterance, over recordings with a reference.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechCounts {
    /// Utterances in the reference.
    pub utterances: usize,
    /// Utterances the detector never heard.
    pub missed: Vec<Miss>,
    /// Utterances heard as part of speech that started before them (the
    /// previous utterance, or noise, not yet ended): no start measured.
    pub merged: usize,
    /// Utterances whose speech was still detected when the next one
    /// started: no end measured.
    pub held: usize,
    /// Ends reported inside an utterance: a pause the detector took for the
    /// end of speech.
    pub cuts: usize,
    /// Speech reported away from every utterance.
    pub false_triggers: usize,
    /// Detection time minus the reference start, in seconds, one per
    /// utterance whose start was heard.
    pub start_delays: Vec<f64>,
    /// End report minus the reference end, in seconds, one per utterance
    /// whose end was heard. It holds the detector's silence before an end.
    pub end_delays: Vec<f64>,
}

impl SpeechCounts {
    /// Adds the counts of another recording.
    pub fn add(&mut self, other: Self) {
        self.utterances += other.utterances;
        self.missed.extend(other.missed);
        self.merged += other.merged;
        self.held += other.held;
        self.cuts += other.cuts;
        self.false_triggers += other.false_triggers;
        self.start_delays.extend(other.start_delays);
        self.end_delays.extend(other.end_delays);
    }
}

/// An utterance the detector never heard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Miss {
    /// File name of its recording.
    pub recording: String,
    /// Reference start, in seconds.
    pub start: f64,
    /// Reference end, in seconds.
    pub end: f64,
}

/// Scores `timeline` of `recording` against utterances given as
/// `(start, end)` in seconds, sorted and not overlapping.
#[must_use]
pub fn score_speech(
    recording: &str,
    timeline: &Timeline,
    utterances: &[(f64, f64)],
) -> SpeechCounts {
    let segments = timeline.segments();
    let total = timeline.seconds();
    let segment_end = |segment: &Segment| segment.end.unwrap_or(total);
    let mut counts = SpeechCounts {
        utterances: utterances.len(),
        ..SpeechCounts::default()
    };
    for (index, &(start, end)) in utterances.iter().enumerate() {
        let next_start = utterances.get(index + 1).map_or(f64::INFINITY, |u| u.0);
        let window_start = start - EARLY_START;
        // Speech that started before the window and goes on past the
        // reference start: the utterance has no start of its own.
        let going_on = segments
            .iter()
            .find(|s| s.start < window_start && segment_end(s) > start);
        // The utterance's own start: the first one in its window.
        let own = segments
            .iter()
            .find(|s| s.start >= window_start && s.start < end + LATE_START);
        match (going_on, own) {
            (None, None) => {
                counts.missed.push(Miss {
                    recording: recording.to_owned(),
                    start,
                    end,
                });
                continue;
            }
            (Some(_), _) => counts.merged += 1,
            (None, Some(own)) => counts.start_delays.push(own.start - start),
        }
        // Segments heard during the utterance: those that started before
        // its end and had not ended before its window.
        let during: Vec<&Segment> = segments
            .iter()
            .filter(|s| s.start < end && segment_end(s) > window_start)
            .collect();
        counts.cuts += during
            .iter()
            .filter_map(|s| s.end)
            .filter(|&t| t > start && t < end)
            .count();
        // The end is that of the segment holding the utterance's end: the
        // last one started before it, or its own start if heard after it.
        let Some(last) = during.last().copied().or(own) else {
            continue;
        };
        match last.end {
            Some(t) if t <= next_start => counts.end_delays.push(t - end),
            Some(_) => counts.held += 1,
            // Still speaking when the recording ended: no end heard.
            None => {}
        }
    }
    counts.false_triggers = segments
        .iter()
        .filter(|s| {
            !utterances.iter().any(|&(start, end)| {
                s.start < end + LATE_START && segment_end(s) > start - EARLY_START
            })
        })
        .count();
    counts
}

/// What a detector heard in a recording that holds no speech to detect.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoiseCounts {
    /// Seconds of audio.
    pub audio_seconds: f64,
    /// Speech starts reported.
    pub triggers: usize,
    /// Seconds reported as speech.
    pub speech_seconds: f64,
}

impl NoiseCounts {
    /// Speech starts per minute of audio.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "trigger counts stay far below 2^52"
    )]
    pub fn triggers_per_minute(&self) -> f64 {
        if self.audio_seconds > 0.0 {
            self.triggers as f64 * 60.0 / self.audio_seconds
        } else {
            0.0
        }
    }
}

/// Scores `timeline` of a recording where every speech report is false.
#[must_use]
pub fn score_noise(timeline: &Timeline) -> NoiseCounts {
    let total = timeline.seconds();
    let segments = timeline.segments();
    NoiseCounts {
        audio_seconds: total,
        triggers: segments.len(),
        speech_seconds: segments
            .iter()
            .map(|s| s.end.unwrap_or(total) - s.start)
            // `sum` of no value is -0.0, which a report prints « -0.0 ».
            .fold(0.0, |sum, seconds| sum + seconds),
    }
}

/// [`SpeechCounts`] summed up for a report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechSummary {
    /// Utterances in the reference.
    pub utterances: usize,
    /// Utterances the detector never heard.
    pub missed: usize,
    /// Which ones.
    pub missed_utterances: Vec<Miss>,
    /// See [`SpeechCounts::merged`].
    pub merged: usize,
    /// See [`SpeechCounts::held`].
    pub held: usize,
    /// See [`SpeechCounts::cuts`].
    pub cuts: usize,
    /// See [`SpeechCounts::false_triggers`].
    pub false_triggers: usize,
    /// Delays of the start, in seconds.
    pub start_delay: Option<DelayStats>,
    /// Delays of the end, in seconds.
    pub end_delay: Option<DelayStats>,
    /// Audio to keep before a detected start so that no heard utterance
    /// loses its beginning: the longest start delay, at least 0, in seconds.
    pub pre_speech_needed: f64,
}

impl From<&SpeechCounts> for SpeechSummary {
    fn from(counts: &SpeechCounts) -> Self {
        Self {
            utterances: counts.utterances,
            missed: counts.missed.len(),
            missed_utterances: counts.missed.clone(),
            merged: counts.merged,
            held: counts.held,
            cuts: counts.cuts,
            false_triggers: counts.false_triggers,
            start_delay: DelayStats::of(&counts.start_delays),
            end_delay: DelayStats::of(&counts.end_delays),
            pre_speech_needed: counts.start_delays.iter().copied().fold(0.0, f64::max),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::vad::timeline::FRAME_SECONDS;

    /// A timeline that says speech over each `(from, to)` frame range.
    fn timeline(frames: usize, speech: &[(usize, usize)]) -> Timeline {
        let mut flags = vec![false; frames];
        for &(from, to) in speech {
            flags[from..to].fill(true);
        }
        Timeline {
            speech: flags,
            compute: vec![Duration::ZERO; frames],
        }
    }

    fn at(frame: usize) -> f64 {
        #[expect(clippy::cast_precision_loss, reason = "small test values")]
        let frame = frame as f64;
        frame * FRAME_SECONDS
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn delays_of_a_start_and_an_end() {
        // Utterance over frames 10 to 40; speech said after frames 17 to 55.
        let counts = score_speech("test.wav", &timeline(100, &[(17, 55)]), &[(at(10), at(40))]);
        assert_eq!(
            (
                counts.missed.len(),
                counts.merged,
                counts.cuts,
                counts.false_triggers
            ),
            (0, 0, 0, 0)
        );
        // Said after frame 17: known at the end of frame 17, 8 frames late.
        assert!(
            close(counts.start_delays[0], at(8)),
            "{:?}",
            counts.start_delays
        );
        // Silence said after frame 55: 16 frames after the end.
        assert!(
            close(counts.end_delays[0], at(16)),
            "{:?}",
            counts.end_delays
        );
        let summary = SpeechSummary::from(&counts);
        assert!(close(summary.pre_speech_needed, at(8)));
    }

    #[test]
    fn an_unheard_utterance_is_missed_and_speech_elsewhere_is_false() {
        let counts = score_speech(
            "test.wav",
            &timeline(200, &[(150, 160)]),
            &[(at(10), at(40))],
        );
        assert_eq!(
            counts.missed,
            [Miss {
                recording: "test.wav".to_owned(),
                start: at(10),
                end: at(40),
            }]
        );
        assert_eq!(counts.false_triggers, 1);
        assert_eq!(counts.start_delays, Vec::<f64>::new());
    }

    #[test]
    fn speech_going_on_before_an_utterance_merges_it_and_holds_the_previous() {
        // Two utterances, one stretch of speech over both.
        let utterances = [(at(10), at(30)), (at(40), at(60))];
        let counts = score_speech("test.wav", &timeline(100, &[(12, 70)]), &utterances);
        assert_eq!(counts.merged, 1);
        assert_eq!(counts.held, 1);
        assert_eq!(counts.start_delays.len(), 1);
        assert_eq!(counts.end_delays.len(), 1);
    }

    #[test]
    fn close_utterances_each_keep_their_start_and_end() {
        // 0.8 s apart (25 frames): the first segment ends 0.5 s after its
        // utterance (min_silence), before the next utterance starts, and
        // within EARLY_START of it.
        let utterances = [(at(10), at(30)), (at(55), at(80))];
        let counts = score_speech(
            "test.wav",
            &timeline(120, &[(17, 47), (62, 96)]),
            &utterances,
        );
        assert_eq!((counts.merged, counts.held), (0, 0), "{counts:?}");
        assert_eq!(counts.start_delays.len(), 2);
        assert_eq!(counts.end_delays.len(), 2);
    }

    #[test]
    fn the_end_is_not_taken_from_a_segment_after_the_utterance() {
        // Utterance over frames 30 to 60, heard 40 to 58 (a cut), then
        // noise from 70 to 100, inside LATE_START of its end.
        let counts = score_speech(
            "test.wav",
            &timeline(150, &[(40, 58), (70, 100)]),
            &[(at(30), at(60))],
        );
        assert_eq!(counts.cuts, 1);
        // Silence said after frame 58, known at its end: one frame early.
        assert!(
            close(counts.end_delays[0], -at(1)),
            "{:?}",
            counts.end_delays
        );
    }

    #[test]
    fn an_end_inside_an_utterance_is_a_cut() {
        let counts = score_speech(
            "test.wav",
            &timeline(100, &[(12, 20), (24, 50)]),
            &[(at(10), at(40))],
        );
        assert_eq!(counts.cuts, 1);
        assert_eq!(counts.false_triggers, 0);
        // The end measured is the last one: silence said after frame 50,
        // known at its end, 11 frames after the utterance's.
        assert!(close(counts.end_delays[0], at(11)));
    }

    #[test]
    fn a_start_just_before_the_reference_counts_as_early() {
        // Two frames (64 ms) before: inside EARLY_START.
        let counts = score_speech("test.wav", &timeline(100, &[(7, 50)]), &[(at(10), at(40))]);
        assert_eq!(counts.merged, 0);
        assert!(close(counts.start_delays[0], -at(2)));
        assert!(close(SpeechSummary::from(&counts).pre_speech_needed, 0.0));
    }

    #[test]
    fn speech_still_going_at_the_end_has_no_end() {
        let counts = score_speech("test.wav", &timeline(50, &[(12, 50)]), &[(at(10), at(40))]);
        assert_eq!(counts.end_delays, Vec::<f64>::new());
        assert_eq!(counts.held, 0);
    }

    #[test]
    fn silence_has_zero_seconds_of_speech_not_minus_zero() {
        let counts = score_noise(&timeline(10, &[]));
        assert!(counts.speech_seconds.is_sign_positive());
    }

    #[test]
    fn noise_counts_triggers_and_seconds() {
        let counts = score_noise(&timeline(1875, &[(10, 20), (1800, 1875)]));
        assert_eq!(counts.triggers, 2);
        // Frames 11 to 20 known as speech, then 1,801 to the end (1,875).
        assert!(close(counts.speech_seconds, at(84)));
        // 1,875 frames are 60 s.
        assert!(close(counts.triggers_per_minute(), 2.0));
    }
}
