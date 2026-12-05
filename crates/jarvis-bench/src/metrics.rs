//! What a bench measures: word error rate, delays, real-time factor, CPU
//! and memory.

pub mod latency;
pub mod normalize;
pub mod resources;
pub mod wer;

use serde::{Deserialize, Serialize};

use crate::corpus::Recording;
use crate::replay::Replay;
use latency::{DelayStats, Delays};
use normalize::normalize;
use wer::{WerCounts, word_errors};

/// Measures of one recording.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingResult {
    /// File name of the recording.
    pub name: String,
    /// Length of the recording, in seconds.
    pub audio_seconds: f64,
    /// Clock time spent inside the engine, in seconds.
    pub busy_seconds: f64,
    /// Errors of the final text against the reference.
    pub wer: WerCounts,
    /// Delays of the text, in seconds; empty for an unpaced replay.
    pub delays: Delays,
    /// The final text, hypotheses joined by a space.
    pub transcript: String,
}

/// Compares a replay with the reference of its recording.
#[must_use]
pub fn evaluate(recording: &Recording, replay: &Replay) -> RecordingResult {
    let words = recording.reference_words();
    let transcript = replay
        .finals()
        .map(|e| e.hypothesis.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let lang = recording.lang;
    let reference: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
    RecordingResult {
        name: recording.name.clone(),
        audio_seconds: replay.audio_seconds,
        busy_seconds: replay.busy_seconds,
        wer: word_errors(&reference, &normalize(&transcript, lang)),
        delays: latency::delays(&recording.utterances, &words, &replay.emissions),
        transcript,
    }
}

/// Measures of a whole corpus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// Recordings replayed.
    pub recordings: usize,
    /// Their total length, in seconds.
    pub audio_seconds: f64,
    /// Errors over every recording.
    pub wer: WerCounts,
    /// Word error rate over every recording: errors / reference words.
    pub wer_rate: f64,
    /// Real-time factor: engine time / audio length. Below 1, the engine
    /// keeps up with speech.
    pub real_time_factor: f64,
    /// Delay of each word in a first hypothesis after its end.
    pub partial_delay: Option<DelayStats>,
    /// Delay of each utterance's final text after the end of speech.
    pub final_delay: Option<DelayStats>,
}

impl Summary {
    /// Pools the results of every recording.
    #[must_use]
    pub fn of(results: &[RecordingResult]) -> Self {
        let mut wer = WerCounts::default();
        let (mut audio, mut busy) = (0.0, 0.0);
        let (mut partial, mut final_text) = (Vec::new(), Vec::new());
        for result in results {
            wer += result.wer;
            audio += result.audio_seconds;
            busy += result.busy_seconds;
            partial.extend_from_slice(&result.delays.partial);
            final_text.extend_from_slice(&result.delays.final_text);
        }
        Self {
            recordings: results.len(),
            audio_seconds: audio,
            wer,
            wer_rate: wer.rate(),
            real_time_factor: if audio > 0.0 { busy / audio } else { 0.0 },
            partial_delay: DelayStats::of(&partial),
            final_delay: DelayStats::of(&final_text),
        }
    }
}
