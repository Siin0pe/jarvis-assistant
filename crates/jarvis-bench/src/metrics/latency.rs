//! Delays of the text after the speech: of each word in a partial
//! hypothesis, and of each utterance's final text.

use serde::{Deserialize, Serialize};

use super::normalize::normalize;
use super::wer::{Step, align};
use crate::corpus::{Recording, ReferenceWord};
use crate::replay::Emission;

/// How far after the audio already given a partial may hold a reference
/// word: the word ends are estimates (see [`ReferenceWord::end`]).
pub const WORD_END_TOLERANCE: f64 = 0.3;

/// How far before the last final a partial may hold a reference word.
pub const WINDOW_BEFORE: f64 = 2.0;

/// Statistics of a series of delays, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DelayStats {
    /// Delays measured.
    pub count: usize,
    /// Mean.
    pub mean: f64,
    /// Median.
    pub median: f64,
    /// 90th percentile.
    pub p90: f64,
    /// Largest.
    pub max: f64,
}

impl DelayStats {
    /// Statistics of `samples`; `None` when there is none.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "delay counts stay far below 2^52"
    )]
    pub fn of(samples: &[f64]) -> Option<Self> {
        // A copy: sorted without reordering the samples lent.
        let mut sorted = samples.to_vec();
        sorted.sort_by(f64::total_cmp);
        let max = *sorted.last()?;
        Some(Self {
            count: sorted.len(),
            mean: sorted.iter().sum::<f64>() / sorted.len() as f64,
            median: percentile(&sorted, 50.0),
            p90: percentile(&sorted, 90.0),
            max,
        })
    }
}

/// Percentile by linear interpolation over sorted values, not empty.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a rank between 0 and the length of the slice"
)]
pub(crate) fn percentile(sorted: &[f64], p: f64) -> f64 {
    let rank = p / 100.0 * (sorted.len() - 1) as f64;
    let (low, high) = (rank.floor() as usize, rank.ceil() as usize);
    sorted[low] + (sorted[high] - sorted[low]) * (rank - low as f64)
}

/// Delays of one replay, in seconds of the recording.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Delays {
    /// For each reference word some hypothesis held: its first hypothesis,
    /// partial or final, minus the end of the word.
    pub partial: Vec<f64>,
    /// For each utterance whose words the final text holds: the final
    /// hypothesis that last held one of them, minus the end of speech.
    pub final_text: Vec<f64>,
}

/// Measures the delays of a paced replay; an unpaced one has none.
///
/// The final text is aligned with the whole reference. Each partial is
/// aligned with the words that end after the previous final (less
/// [`WINDOW_BEFORE`]) and before the audio given (plus
/// [`WORD_END_TOLERANCE`]).
///
/// `words` are the reference words of `recording`, in its language.
#[must_use]
pub fn delays(recording: &Recording, words: &[ReferenceWord], emissions: &[Emission]) -> Delays {
    let mut first_seen: Vec<Option<f64>> = vec![None; words.len()];
    let mut window_start = f64::NEG_INFINITY;
    let mut final_words: Vec<(String, f64)> = Vec::new();

    for emission in emissions {
        let Some(at) = emission.audio_time else {
            return Delays::default();
        };
        let hypothesis = normalize(&emission.hypothesis.text, recording.lang);
        let low = words.partition_point(|w| w.end < window_start);
        let high = words.partition_point(|w| w.end <= emission.audio_position + WORD_END_TOLERANCE);
        // Once every word of the window has a delay, no alignment adds one.
        if first_seen[low..high.max(low)].iter().any(Option::is_none) {
            for step in align(&words[low..high], &hypothesis) {
                if let Step::Match { reference, .. } = step {
                    first_seen[low + reference].get_or_insert(at);
                }
            }
        }
        if emission.hypothesis.is_final {
            window_start = emission.audio_position - WINDOW_BEFORE;
            final_words.extend(hypothesis.into_iter().map(|word| (word, at)));
        }
    }

    let partial = words
        .iter()
        .zip(&first_seen)
        .filter_map(|(word, seen)| seen.map(|at| at - word.end))
        .collect();

    let utterances = &recording.utterances;
    let mut last_final: Vec<Option<f64>> = vec![None; utterances.len()];
    let final_texts: Vec<&str> = final_words.iter().map(|(w, _)| w.as_str()).collect();
    for step in align(words, &final_texts) {
        if let Step::Match {
            reference,
            hypothesis,
        } = step
        {
            let at = final_words[hypothesis].1;
            let slot = &mut last_final[words[reference].utterance];
            *slot = Some(slot.map_or(at, |seen: f64| seen.max(at)));
        }
    }
    let final_text = utterances
        .iter()
        .zip(&last_final)
        .filter_map(|(utterance, at)| at.map(|at| at - utterance.end))
        .collect();

    Delays {
        partial,
        final_text,
    }
}

#[cfg(test)]
mod tests {
    use super::{DelayStats, Delays, Emission, Recording, delays};
    use crate::corpus::{Utterance, reference_words};
    use crate::metrics::normalize::Lang;
    use crate::replay::Hypothesis;

    fn emission(text: &str, is_final: bool, position: f64, at: Option<f64>) -> Emission {
        Emission {
            hypothesis: Hypothesis {
                text: text.into(),
                is_final,
                lang: None,
            },
            audio_position: position,
            audio_time: at,
        }
    }

    fn recording(utterances: &[Utterance]) -> Recording {
        Recording {
            name: "a.wav".into(),
            lang: Lang::Fr,
            samples: Vec::new(),
            utterances: utterances.to_vec(),
        }
    }

    fn utterance(start: f64, end: f64, text: &str) -> Utterance {
        Utterance {
            audio: "a.wav".into(),
            start,
            end,
            lang: Lang::Fr,
            text: text.into(),
        }
    }

    #[test]
    fn percentiles() {
        let values: Vec<f64> = (1..=10).map(f64::from).collect();
        let stats = DelayStats::of(&values).unwrap();
        assert!((stats.median - 5.5).abs() < 1e-12);
        assert!((stats.p90 - 9.1).abs() < 1e-12);
        assert!((stats.max - 10.0).abs() < 1e-12);
        assert!((stats.mean - 5.5).abs() < 1e-12);
        assert!(DelayStats::of(&[]).is_none());
    }

    #[test]
    fn partial_and_final_delays() {
        // « Bonjour » ends at 0.5 s (7 of 13 characters over 0.2 → 1.4 s
        // gives 0.2 + 1.2 × 7 / 13), « Jarvis » at 1.4 s.
        let utterances = [utterance(0.2, 1.4, "Bonjour Jarvis")];
        let words = reference_words(&utterances);
        let bonjour_end = 0.2 + 1.2 * 7.0 / 13.0;
        let emissions = [
            emission("Bonjour", false, 0.8, Some(0.9)),
            emission("bonjour jarvis", false, 1.5, Some(1.6)),
            emission("Bonjour, Jarvis.", true, 1.9, Some(2.0)),
        ];
        let delays = delays(&recording(&utterances), &words, &emissions);
        assert_eq!(delays.partial.len(), 2);
        assert!((delays.partial[0] - (0.9 - bonjour_end)).abs() < 1e-9);
        assert!((delays.partial[1] - 0.2).abs() < 1e-9);
        assert_eq!(delays.final_text.len(), 1);
        assert!((delays.final_text[0] - 0.6).abs() < 1e-9);
    }

    #[test]
    fn a_wrong_word_has_no_delay_and_an_unpaced_replay_none() {
        let utterances = [utterance(0.0, 1.0, "ticket")];
        let words = reference_words(&utterances);
        let wrong = [emission("tiquet", true, 1.0, Some(1.5))];
        let measured = delays(&recording(&utterances), &words, &wrong);
        assert!(measured.partial.is_empty() && measured.final_text.is_empty());
        let unpaced = [emission("ticket", true, 1.0, None)];
        assert_eq!(
            delays(&recording(&utterances), &words, &unpaced),
            Delays::default()
        );
    }

    #[test]
    fn a_partial_never_matches_words_not_yet_heard() {
        // The second « oui » ends at 5 s: a partial at 1 s holds the first.
        let utterances = [utterance(0.0, 1.0, "oui"), utterance(4.0, 5.0, "oui")];
        let words = reference_words(&utterances);
        let emissions = [
            emission("oui", false, 1.0, Some(1.1)),
            emission("oui", true, 1.4, Some(1.5)),
            emission("oui", true, 5.2, Some(5.3)),
        ];
        let measured = delays(&recording(&utterances), &words, &emissions);
        assert_eq!(measured.partial.len(), 2);
        assert!((measured.partial[0] - 0.1).abs() < 1e-9);
        assert!((measured.partial[1] - 0.3).abs() < 1e-9);
        assert!((measured.final_text[0] - 0.5).abs() < 1e-9);
        assert!((measured.final_text[1] - 0.3).abs() < 1e-9);
    }
}
