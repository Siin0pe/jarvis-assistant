//! A model that only transcribes whole audio, passed over a stream in a
//! sliding window. Ported from Kobi's `kobi-stt` (`window.rs`, same author)
//! with a speech detector for the end of utterance.
//!
//! While speech goes on, the audio of the utterance so far is transcribed
//! again every `step`; the words on which two transcriptions in a row agree
//! (« local agreement ») come out in a partial text. When the speech
//! detector closes the utterance, its whole audio is transcribed once more
//! into the final text.

use std::fmt;

use jarvis_voice::{SpeechDetector, SpeechEvent, Vad};

use super::offline::OfflineModel;
use crate::replay::{EngineError, EngineInfo, Hypothesis, Recognizer};
use crate::wav::SAMPLE_RATE;

/// Transcribes a whole piece of audio.
pub trait Transcriber {
    /// The text of `samples`, 16 kHz mono.
    ///
    /// # Errors
    ///
    /// When the model fails.
    fn transcribe(&self, samples: &[f32]) -> Result<String, EngineError>;
}

impl Transcriber for OfflineModel {
    fn transcribe(&self, samples: &[f32]) -> Result<String, EngineError> {
        Self::transcribe(self, samples)
    }
}

/// Finds where utterances start and end.
pub trait SpeechGate {
    /// Takes the next samples.
    ///
    /// # Errors
    ///
    /// When a finished utterance cannot be read back whole.
    fn accept(&mut self, samples: &[f32]) -> Result<(), EngineError>;
    /// The audio is over: the utterance in progress ends.
    ///
    /// # Errors
    ///
    /// When that utterance cannot be read back whole.
    fn flush(&mut self) -> Result<(), EngineError>;
    /// Whether speech is going on.
    fn is_speech(&self) -> bool;
    /// The audio of the oldest finished utterance, if any.
    fn next_utterance(&mut self) -> Option<Vec<f32>>;
}

/// The product's [`SpeechDetector`] as a gate: an utterance runs from a
/// [`SpeechEvent::Start`] to the next [`SpeechEvent::End`], read back from
/// its history.
pub struct DetectorGate<V> {
    detector: SpeechDetector<V>,
    events: Vec<SpeechEvent>,
    /// Start of the utterance in progress.
    start: Option<u64>,
    done: std::collections::VecDeque<Vec<f32>>,
}

impl<V> fmt::Debug for DetectorGate<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DetectorGate")
            .field("start", &self.start)
            .finish_non_exhaustive()
    }
}

impl<V: Vad> DetectorGate<V> {
    /// A gate over `detector`. Its history must hold the longest utterance,
    /// from `pre_speech` before it to the end of the silence that ends it.
    #[must_use]
    pub fn new(detector: SpeechDetector<V>) -> Self {
        Self {
            detector,
            events: Vec::new(),
            start: None,
            done: std::collections::VecDeque::new(),
        }
    }

    fn handle(&mut self, event: SpeechEvent) -> Result<(), EngineError> {
        match event {
            SpeechEvent::Start { from, .. } => self.start = Some(from),
            SpeechEvent::End { at } => {
                let Some(from) = self.start.take() else {
                    return Ok(());
                };
                // A start already out of the history would cut words that
                // the WER would count as the model's: the history is too
                // short for the settings.
                let mut samples = Vec::new();
                self.detector
                    .history()
                    .read(from..at, &mut samples)
                    .map_err(|e| {
                        EngineError(format!("utterance {from}..{at} not read back whole: {e}"))
                    })?;
                self.done.push_back(samples);
            }
        }
        Ok(())
    }
}

impl<V: Vad> SpeechGate for DetectorGate<V> {
    fn accept(&mut self, samples: &[f32]) -> Result<(), EngineError> {
        let mut events = std::mem::take(&mut self.events);
        self.detector.push(samples, &mut events);
        let handled = events.drain(..).try_for_each(|event| self.handle(event));
        self.events = events;
        handled
    }

    fn flush(&mut self) -> Result<(), EngineError> {
        match self.detector.finish() {
            Some(end) => self.handle(end),
            None => Ok(()),
        }
    }

    fn is_speech(&self) -> bool {
        self.detector.is_speaking()
    }

    fn next_utterance(&mut self) -> Option<Vec<f32>> {
        self.done.pop_front()
    }
}

/// Audio kept before speech is detected, so its first word is whole.
const PREROLL_SAMPLES: usize = SAMPLE_RATE as usize / 2;

/// A sliding window over a [`Transcriber`], cut by a [`SpeechGate`].
pub struct SlidingWindow<T, G> {
    model: T,
    gate: G,
    info: EngineInfo,
    step: usize,
    /// Audio of the utterance in progress, preroll included.
    buffer: Vec<f32>,
    /// Samples received since the last transcription of the window.
    since_step: usize,
    /// Words of the last transcription of the window.
    previous: Vec<String>,
    /// Words already given in a partial.
    shown: usize,
}

impl<T, G> fmt::Debug for SlidingWindow<T, G> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SlidingWindow")
            .field("info", &self.info)
            .field("step", &self.step)
            .finish_non_exhaustive()
    }
}

/// A word as two transcriptions compare it: lower case, letters and digits.
fn key(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Leading words on which two transcriptions agree.
fn agreement(previous: &[String], current: &[String]) -> usize {
    previous
        .iter()
        .zip(current)
        .take_while(|(a, b)| key(a) == key(b))
        .count()
}

impl<T: Transcriber, G: SpeechGate> SlidingWindow<T, G> {
    /// A window that transcribes the utterance again every `step_samples`.
    ///
    /// # Errors
    ///
    /// A step of zero samples.
    pub fn new(
        model: T,
        gate: G,
        step_samples: usize,
        info: EngineInfo,
    ) -> Result<Self, EngineError> {
        if step_samples == 0 {
            return Err(EngineError(
                "the window step holds at least one sample".into(),
            ));
        }
        Ok(Self {
            model,
            gate,
            info,
            step: step_samples,
            buffer: Vec::new(),
            since_step: 0,
            previous: Vec::new(),
            shown: 0,
        })
    }

    /// The final texts of the utterances the gate closed.
    /// Starts afresh for the next utterance.
    fn reset(&mut self) {
        self.buffer.clear();
        self.previous.clear();
        self.shown = 0;
        self.since_step = 0;
    }

    fn finals(&mut self) -> Result<Vec<Hypothesis>, EngineError> {
        let mut out = Vec::new();
        while let Some(utterance) = self.gate.next_utterance() {
            let text = self.model.transcribe(&utterance)?;
            if !text.is_empty() {
                out.push(Hypothesis {
                    text,
                    is_final: true,
                    lang: None,
                });
            }
            self.reset();
        }
        Ok(out)
    }
}

impl<T: Transcriber, G: SpeechGate> Recognizer for SlidingWindow<T, G> {
    fn describe(&self) -> EngineInfo {
        self.info.clone()
    }

    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Hypothesis>, EngineError> {
        self.gate.accept(samples)?;
        self.buffer.extend_from_slice(samples);
        self.since_step += samples.len();
        let mut out = self.finals()?;
        if self.gate.is_speech() {
            if self.since_step >= self.step {
                self.since_step = 0;
                let words: Vec<String> = self
                    .model
                    .transcribe(&self.buffer)?
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect();
                let agreed = agreement(&self.previous, &words);
                if agreed > self.shown {
                    out.push(Hypothesis {
                        text: words[..agreed].join(" "),
                        is_final: false,
                        lang: None,
                    });
                    self.shown = agreed;
                }
                self.previous = words;
            }
        } else if self.previous.is_empty() {
            // Silence before any speech: keep only the preroll.
            let excess = self.buffer.len().saturating_sub(PREROLL_SAMPLES);
            self.buffer.drain(..excess);
            self.since_step = 0;
        }
        Ok(out)
    }

    fn finish(&mut self) -> Result<Vec<Hypothesis>, EngineError> {
        self.gate.flush()?;
        let out = self.finals()?;
        self.reset();
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// Speech is any sample above 0; an utterance ends after `silence`
    /// samples at 0.
    struct LevelGate {
        silence: usize,
        current: Vec<f32>,
        quiet: usize,
        done: Vec<Vec<f32>>,
    }

    impl SpeechGate for LevelGate {
        fn accept(&mut self, samples: &[f32]) -> Result<(), EngineError> {
            for &sample in samples {
                if sample > 0.0 {
                    self.current.push(sample);
                    self.quiet = 0;
                } else if !self.current.is_empty() {
                    self.quiet += 1;
                    if self.quiet >= self.silence {
                        self.done.push(std::mem::take(&mut self.current));
                    }
                }
            }
            Ok(())
        }

        fn flush(&mut self) -> Result<(), EngineError> {
            if !self.current.is_empty() {
                self.done.push(std::mem::take(&mut self.current));
            }
            Ok(())
        }

        fn is_speech(&self) -> bool {
            !self.current.is_empty()
        }

        fn next_utterance(&mut self) -> Option<Vec<f32>> {
            (!self.done.is_empty()).then(|| self.done.remove(0))
        }
    }

    /// Says one word per 1,000 voiced samples, from a script; the word
    /// being said is heard wrong once (« minuteurs »), then right.
    struct Script {
        words: Vec<&'static str>,
        calls: RefCell<usize>,
    }

    impl Transcriber for Script {
        fn transcribe(&self, samples: &[f32]) -> Result<String, EngineError> {
            *self.calls.borrow_mut() += 1;
            let voiced = samples.iter().filter(|&&s| s > 0.0).count();
            let n = (voiced / 1_000).min(self.words.len());
            let mut words: Vec<String> = self.words[..n].iter().map(|w| (*w).to_owned()).collect();
            if *self.calls.borrow() == 3
                && let Some(last) = words.last_mut()
            {
                last.push('s');
            }
            Ok(words.join(" "))
        }
    }

    fn info() -> EngineInfo {
        EngineInfo {
            name: "window".into(),
            model: "script".into(),
            version: String::new(),
            threads: 1,
        }
    }

    fn window(silence: usize) -> SlidingWindow<Script, LevelGate> {
        let model = Script {
            words: vec!["Mets", "un", "minuteur.", "Merci."],
            calls: RefCell::new(0),
        };
        let gate = LevelGate {
            silence,
            current: Vec::new(),
            quiet: 0,
            done: Vec::new(),
        };
        SlidingWindow::new(model, gate, 1_000, info()).unwrap()
    }

    #[test]
    fn partials_hold_only_agreed_words_then_the_final_holds_all() {
        let mut engine = window(1_500);
        let mut out = Vec::new();
        // 3,500 voiced samples in frames of 500, then 2,000 of silence.
        for _ in 0..7 {
            out.extend(engine.accept(&[0.5; 500]).unwrap());
        }
        for _ in 0..4 {
            out.extend(engine.accept(&[0.0; 500]).unwrap());
        }
        let texts: Vec<(&str, bool)> = out.iter().map(|h| (h.text.as_str(), h.is_final)).collect();
        // Transcriptions at 1,000 (« Mets »), 2,000 (« Mets un »), 3,000
        // (« Mets un minuteurs. », heard wrong): « Mets » is agreed at the
        // second, « un » at the third; the final comes after the silence.
        assert_eq!(
            texts,
            [
                ("Mets", false),
                ("Mets un", false),
                ("Mets un minuteur.", true)
            ]
        );
    }

    #[test]
    fn finish_closes_the_utterance_and_starts_afresh() {
        let mut engine = window(10_000);
        engine.accept(&[0.5; 2_000]).unwrap();
        let last = engine.finish().unwrap();
        assert_eq!(last.len(), 1);
        assert!(last[0].is_final);
        assert_eq!(last[0].text, "Mets un");
        // Silence before speech keeps only the preroll and transcribes
        // nothing.
        let calls = *engine.model.calls.borrow();
        let silence = vec![0.0; 20_000];
        assert_eq!(engine.accept(&silence).unwrap(), []);
        assert_eq!(engine.buffer.len(), PREROLL_SAMPLES);
        assert_eq!(*engine.model.calls.borrow(), calls);
    }

    #[test]
    fn a_zero_step_is_refused() {
        let model = Script {
            words: Vec::new(),
            calls: RefCell::new(0),
        };
        let gate = LevelGate {
            silence: 1,
            current: Vec::new(),
            quiet: 0,
            done: Vec::new(),
        };
        assert!(SlidingWindow::new(model, gate, 0, info()).is_err());
    }
}
