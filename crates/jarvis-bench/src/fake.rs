//! A fake recognizer that says a script at known delays: it takes the bench
//! through every step without a model, and its numbers are known in advance.

use std::sync::Arc;
use std::time::Duration;

use crate::corpus::Utterance;
use crate::metrics::normalize::normalize;
use crate::replay::{EngineError, EngineInfo, Hypothesis, ManualClock, Recognizer};
use crate::wav::SAMPLE_RATE;

/// A word of the script, with the time it ends in the recording.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptedWord {
    /// The word as the engine writes it.
    pub text: String,
    /// End of the word in the recording, in seconds.
    pub end: f64,
}

/// An utterance of the script.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptedUtterance {
    /// Its words, in order.
    pub words: Vec<ScriptedWord>,
    /// End of speech, in seconds.
    pub end: f64,
}

/// Says a script, one recording at a time.
///
/// Each word comes out in a partial hypothesis `partial_delay` after it ends
/// in the recording; each utterance comes out final `final_delay` after its
/// end of speech, or when the stream finishes. Delays are seconds of the
/// recording, so they hold at any replay speed.
#[derive(Debug)]
pub struct ScriptedRecognizer {
    scripts: Vec<Vec<ScriptedUtterance>>,
    partial_delay: f64,
    final_delay: f64,
    cost: Option<(Arc<ManualClock>, f64)>,
    /// Index of the recording being heard.
    recording: usize,
    /// Seconds of the recording received.
    position: f64,
    /// Next utterance to finish in the current recording.
    utterance: usize,
    /// Words of that utterance already given in a partial.
    shown: usize,
}

impl ScriptedRecognizer {
    /// A recognizer that says `scripts`, one per recording, in the order of
    /// the replays.
    #[must_use]
    pub fn new(scripts: Vec<Vec<ScriptedUtterance>>, partial_delay: f64, final_delay: f64) -> Self {
        Self {
            scripts,
            partial_delay,
            final_delay,
            cost: None,
            recording: 0,
            position: 0.0,
            utterance: 0,
            shown: 0,
        }
    }

    /// A recognizer that says the reference of each recording word for
    /// word, with its punctuation and case: the bench must find no error.
    #[must_use]
    pub fn from_reference(
        recordings: &[&[Utterance]],
        partial_delay: f64,
        final_delay: f64,
    ) -> Self {
        let scripts = recordings
            .iter()
            .map(|utterances| utterances.iter().map(script).collect())
            .collect();
        Self::new(scripts, partial_delay, final_delay)
    }

    /// Simulates the computation: each call moves `clock` forward by
    /// `ratio` times the audio it gets (0.5: half real time).
    #[must_use]
    pub fn with_cost(mut self, clock: Arc<ManualClock>, ratio: f64) -> Self {
        self.cost = Some((clock, ratio));
        self
    }

    fn current(&self) -> &[ScriptedUtterance] {
        self.scripts.get(self.recording).map_or(&[], Vec::as_slice)
    }

    /// Hypotheses due at the current position.
    fn due(&mut self) -> Vec<Hypothesis> {
        let mut out = Vec::new();
        while let Some(utterance) = self.current().get(self.utterance) {
            if self.position + 1e-9 >= utterance.end + self.final_delay {
                out.push(say(&utterance.words, true));
                self.utterance += 1;
                self.shown = 0;
                continue;
            }
            let heard = utterance
                .words
                .iter()
                .take_while(|w| self.position + 1e-9 >= w.end + self.partial_delay)
                .count();
            if heard > self.shown {
                out.push(say(&utterance.words[..heard], false));
                self.shown = heard;
            }
            break;
        }
        out
    }
}

fn say(words: &[ScriptedWord], is_final: bool) -> Hypothesis {
    let text = words
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    Hypothesis { text, is_final }
}

/// The words of an utterance as written, each ending where the reference
/// ends its last normalized word (see [`crate::corpus::reference_words`]).
#[allow(
    clippy::cast_precision_loss,
    reason = "character counts stay far below 2^52"
)]
fn script(utterance: &Utterance) -> ScriptedUtterance {
    let length = |word: &str| -> usize {
        normalize(word, utterance.lang)
            .iter()
            .map(|token| token.chars().count())
            .sum()
    };
    let raw: Vec<&str> = utterance.text.split_whitespace().collect();
    let total: usize = raw.iter().map(|word| length(word)).sum();
    let span = utterance.end - utterance.start;
    let mut said = 0;
    let words = raw
        .iter()
        .map(|text| {
            said += length(text);
            ScriptedWord {
                text: (*text).to_owned(),
                end: utterance.start + span * said as f64 / total.max(1) as f64,
            }
        })
        .collect();
    ScriptedUtterance {
        words,
        end: utterance.end,
    }
}

impl Recognizer for ScriptedRecognizer {
    fn describe(&self) -> EngineInfo {
        EngineInfo {
            name: "fake".into(),
            model: format!(
                "script, partial +{:.3} s, final +{:.3} s",
                self.partial_delay, self.final_delay
            ),
            version: env!("CARGO_PKG_VERSION").into(),
            threads: 1,
        }
    }

    #[allow(
        clippy::cast_precision_loss,
        reason = "sample counts stay far below 2^52"
    )]
    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Hypothesis>, EngineError> {
        let seconds = samples.len() as f64 / f64::from(SAMPLE_RATE);
        if let Some((clock, ratio)) = &self.cost {
            clock.advance(Duration::from_secs_f64(seconds * ratio));
        }
        self.position += seconds;
        Ok(self.due())
    }

    fn finish(&mut self) -> Result<Vec<Hypothesis>, EngineError> {
        self.position = f64::INFINITY;
        let out = self.due();
        self.recording += 1;
        self.position = 0.0;
        self.utterance = 0;
        self.shown = 0;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, end: f64) -> ScriptedWord {
        ScriptedWord {
            text: text.into(),
            end,
        }
    }

    #[test]
    fn partials_then_final_at_their_delays() {
        let script = vec![ScriptedUtterance {
            words: vec![word("Bonjour", 0.4), word("Jarvis.", 1.0)],
            end: 1.0,
        }];
        let mut engine = ScriptedRecognizer::new(vec![script], 0.2, 0.5);
        let frame = vec![0.0; 3200]; // 200 ms
        let mut out = Vec::new();
        for _ in 0..10 {
            out.push(engine.accept(&frame).unwrap());
        }
        // Positions 0.2 … 2.0 s: « Bonjour » at 0.6, « Jarvis. » at 1.2,
        // the final at 1.5.
        let at = |k: usize| out[k].iter().map(|h| (h.text.as_str(), h.is_final));
        assert!(out[..2].iter().all(Vec::is_empty));
        assert_eq!(at(2).collect::<Vec<_>>(), [("Bonjour", false)]);
        assert!(out[3..5].iter().all(Vec::is_empty));
        assert_eq!(at(5).collect::<Vec<_>>(), [("Bonjour Jarvis.", false)]);
        assert_eq!(at(7).collect::<Vec<_>>(), [("Bonjour Jarvis.", true)]);
        assert_eq!(engine.finish().unwrap(), []);
    }

    #[test]
    fn finish_ends_the_utterance_and_moves_to_the_next_recording() {
        let one = vec![ScriptedUtterance {
            words: vec![word("un", 0.5)],
            end: 0.5,
        }];
        let two = vec![ScriptedUtterance {
            words: vec![word("deux", 0.1)],
            end: 0.1,
        }];
        let mut engine = ScriptedRecognizer::new(vec![one, two], 0.0, 9.0);
        assert_eq!(engine.accept(&[0.0; 1600]).unwrap(), []);
        let last = engine.finish().unwrap();
        assert_eq!(last, [say(&[word("un", 0.5)], true)]);
        let next = engine.accept(&[0.0; 3200]).unwrap();
        assert_eq!(next, [say(&[word("deux", 0.1)], false)]);
    }
}
