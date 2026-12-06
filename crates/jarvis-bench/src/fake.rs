//! A fake recognizer that says a script at known delays: it takes the bench
//! through every step without a model, and its numbers are known in advance.

use std::sync::Arc;
use std::time::Duration;

use crate::corpus::{Recording, Utterance, word_ends};
use crate::metrics::normalize::normalize;
use crate::replay::{EngineError, EngineInfo, Hypothesis, ManualClock, Recognizer};
use crate::wav::{self, SAMPLE_RATE};

/// A word of the script, with the time it ends in the recording.
#[derive(Debug, Clone, PartialEq)]
struct ScriptedWord {
    /// The word as the engine writes it.
    text: String,
    /// End of the word in the recording, in seconds.
    end: f64,
}

/// An utterance of the script.
#[derive(Debug, Clone, PartialEq)]
struct ScriptedUtterance {
    /// Its words, in order.
    words: Vec<ScriptedWord>,
    /// End of speech, in seconds.
    end: f64,
}

/// An utterance with the sample from which each hypothesis is due.
#[derive(Debug)]
struct Due {
    words: Vec<(String, usize)>,
    final_at: usize,
}

/// How far the hypotheses are due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Until {
    /// Up to the samples received so far.
    Now,
    /// All of them: the stream has ended.
    End,
}

/// Says a script, one recording at a time.
///
/// Each word comes out in a partial hypothesis `partial_delay` after it ends
/// in the recording; each utterance comes out final `final_delay` after its
/// end of speech, or when the stream finishes. Delays are seconds of the
/// recording, so they hold at any replay speed; the engine counts samples,
/// so a delay that falls on a frame's end is met exactly.
#[derive(Debug)]
pub struct ScriptedRecognizer {
    scripts: Vec<Vec<Due>>,
    partial_delay: f64,
    final_delay: f64,
    cost: Option<(Arc<ManualClock>, f64)>,
    /// Index of the recording being heard.
    recording: usize,
    /// Samples of the recording received.
    received: usize,
    /// Next utterance to finish in the current recording.
    utterance: usize,
    /// Words of that utterance already given in a partial.
    shown: usize,
}

/// The sample at which `seconds` of the recording have been heard.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a time in a recording, positive and far below usize::MAX samples"
)]
fn sample_at(seconds: f64) -> usize {
    (seconds * f64::from(SAMPLE_RATE)).round().max(0.0) as usize
}

impl ScriptedRecognizer {
    /// A recognizer that says `scripts`, one per recording, in the order of
    /// the replays.
    fn new(scripts: Vec<Vec<ScriptedUtterance>>, partial_delay: f64, final_delay: f64) -> Self {
        let scripts = scripts
            .into_iter()
            .map(|utterances| {
                utterances
                    .into_iter()
                    .map(|utterance| Due {
                        words: utterance
                            .words
                            .into_iter()
                            .map(|w| (w.text, sample_at(w.end + partial_delay)))
                            .collect(),
                        final_at: sample_at(utterance.end + final_delay),
                    })
                    .collect()
            })
            .collect();
        Self {
            scripts,
            partial_delay,
            final_delay,
            cost: None,
            recording: 0,
            received: 0,
            utterance: 0,
            shown: 0,
        }
    }

    /// A recognizer that says the reference of each recording word for
    /// word, with its punctuation and case: the bench must find no error.
    #[must_use]
    pub fn from_reference(recordings: &[Recording], partial_delay: f64, final_delay: f64) -> Self {
        let scripts = recordings
            .iter()
            .map(|recording| recording.utterances.iter().map(script).collect())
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

    /// Hypotheses due `until` the current position, or every one left at
    /// the end of the stream.
    fn due(&mut self, until: Until) -> Vec<Hypothesis> {
        let mut out = Vec::new();
        let script = self
            .scripts
            .get(self.recording)
            .map_or(&[][..], Vec::as_slice);
        while let Some(utterance) = script.get(self.utterance) {
            if until == Until::End || self.received >= utterance.final_at {
                out.push(say(&utterance.words, true));
                self.utterance += 1;
                self.shown = 0;
                continue;
            }
            let heard = utterance
                .words
                .iter()
                .take_while(|(_, at)| self.received >= *at)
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

fn say(words: &[(String, usize)], is_final: bool) -> Hypothesis {
    let text = words
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    Hypothesis { text, is_final }
}

/// The words of an utterance as written, each ending where the reference
/// ends its last normalized word: the same [`word_ends`] as the reference.
fn script(utterance: &Utterance) -> ScriptedUtterance {
    let raw: Vec<&str> = utterance.text.split_whitespace().collect();
    let lengths: Vec<usize> = raw
        .iter()
        .map(|word| {
            normalize(word, utterance.lang)
                .iter()
                .map(|token| token.chars().count())
                .sum()
        })
        .collect();
    let words = raw
        .iter()
        .zip(word_ends(utterance, &lengths))
        .map(|(text, end)| ScriptedWord {
            text: (*text).to_owned(),
            end,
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

    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Hypothesis>, EngineError> {
        if let Some((clock, ratio)) = &self.cost {
            clock.advance(Duration::from_secs_f64(wav::seconds(samples.len()) * ratio));
        }
        self.received += samples.len();
        Ok(self.due(Until::Now))
    }

    fn finish(&mut self) -> Result<Vec<Hypothesis>, EngineError> {
        let out = self.due(Until::End);
        self.recording += 1;
        self.received = 0;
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
        assert_eq!(
            last,
            [Hypothesis {
                text: "un".into(),
                is_final: true
            }]
        );
        let next = engine.accept(&[0.0; 3200]).unwrap();
        assert_eq!(
            next,
            [Hypothesis {
                text: "deux".into(),
                is_final: false
            }]
        );
    }
}
