//! What a bench measures: word error rate, delays, real-time factor, CPU
//! and memory.

pub mod language;
pub mod latency;
pub mod normalize;
pub mod resources;
pub mod wer;

use serde::{Deserialize, Serialize};

use crate::corpus::Recording;
use crate::replay::Replay;
use language::LanguageCounts;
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
    /// Utterances of the reference.
    pub utterances: usize,
    /// Final texts that came out while an utterance was still being said:
    /// the engine ended it at a pause.
    pub early_finals: usize,
    /// Language of the final texts.
    pub language: LanguageCounts,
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
    RecordingResult {
        // A copy: the report owns the name, the recording is lent.
        name: recording.name.clone(),
        audio_seconds: replay.audio_seconds,
        busy_seconds: replay.busy_seconds,
        wer: word_errors(&words, &normalize(&transcript, recording.lang)),
        delays: latency::delays(recording, &words, &replay.emissions),
        utterances: recording.utterances.len(),
        early_finals: early_finals(recording, replay),
        language: LanguageCounts::of(recording.lang, replay.finals().map(|e| &e.hypothesis)),
        transcript,
    }
}

/// Final texts given while the audio given was inside an utterance, after
/// its start and before its end.
fn early_finals(recording: &Recording, replay: &Replay) -> usize {
    replay
        .finals()
        .filter(|e| !e.hypothesis.text.trim().is_empty())
        .filter(|e| {
            recording
                .utterances
                .iter()
                .any(|u| u.start < e.audio_position && e.audio_position < u.end)
        })
        .count()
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
    /// Utterances of the reference.
    pub utterances: usize,
    /// Final texts given inside an utterance.
    pub early_finals: usize,
    /// Language of the final texts.
    pub language: LanguageCounts,
}

impl Summary {
    /// Pools the results of every recording.
    #[must_use]
    pub fn of(results: &[RecordingResult]) -> Self {
        let mut wer = WerCounts::default();
        let mut language = LanguageCounts::default();
        let (mut utterances, mut early_finals) = (0, 0);
        let (mut audio, mut busy) = (0.0, 0.0);
        let (mut partial, mut final_text) = (Vec::new(), Vec::new());
        for result in results {
            wer += result.wer;
            language += result.language;
            utterances += result.utterances;
            early_finals += result.early_finals;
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
            utterances,
            early_finals,
            language,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::normalize::Lang;
    use super::{Recording, Replay, Summary, evaluate};
    use crate::corpus::Utterance;
    use crate::replay::{Emission, Hypothesis};

    fn final_at(text: &str, position: f64) -> Emission {
        Emission {
            hypothesis: Hypothesis {
                text: text.into(),
                is_final: true,
                lang: None,
            },
            audio_position: position,
            audio_time: Some(position),
        }
    }

    #[test]
    fn a_final_inside_an_utterance_is_early() {
        let recording = Recording {
            name: "a.wav".into(),
            lang: Lang::Fr,
            samples: Vec::new(),
            utterances: vec![Utterance {
                audio: "a.wav".into(),
                start: 1.0,
                end: 4.0,
                lang: Lang::Fr,
                text: "Rappelle-moi d'appeler Claire demain.".into(),
            }],
        };
        let replay = Replay {
            audio_seconds: 6.0,
            wall_seconds: 6.0,
            busy_seconds: 1.0,
            emissions: vec![
                // Cut at a pause after « Claire », then the rest after the end.
                final_at("Rappelle-moi d'appeler Claire.", 3.0),
                final_at("", 3.5),
                final_at("Demain.", 4.8),
            ],
        };
        let result = evaluate(&recording, &replay);
        assert_eq!(result.early_finals, 1);
        assert_eq!(result.utterances, 1);
        assert_eq!(result.wer.errors(), 0);
        assert_eq!(result.language.finals, 2);
        assert_eq!(result.language.by_engine, 0);
        assert_eq!(result.language.correct, 0);
        let summary = Summary::of(&[result.clone(), result]);
        assert_eq!((summary.early_finals, summary.utterances), (2, 2));
        assert_eq!(summary.language.finals, 4);
    }
}
