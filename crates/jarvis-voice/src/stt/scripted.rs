//! A scripted speech recognizer, for the tests of the rest of the chain
//! (end of utterance, `voice.final`, the listening loop): it plays a script
//! of utterances against the amount of audio it is given, as a real engine
//! would, with no model.

use std::collections::VecDeque;
use std::time::Duration;

use jarvis_protocol::Lang;

use super::ports::{SttEngine, SttError, Transcript};
use crate::vad::{SAMPLE_RATE, samples_in};

/// One utterance of a [`ScriptedStt`]'s script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptedUtterance {
    /// The final text. Partial texts give its words one by one.
    pub text: String,
    /// The language given with each transcript.
    pub lang: Option<Lang>,
    /// Audio before its first word: after the start, the last reset or the
    /// previous utterance's final text.
    pub silence_before: Duration,
}

/// Where the script stands in the current utterance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Before the first word.
    Waiting,
    /// This many words given as partial text.
    Speaking(usize),
    /// Every word given; waiting for the end silence.
    Ending,
}

/// A speech recognizer that plays a script: after an utterance's
/// `silence_before`, one more word as partial text every `word_every` of
/// audio, then the whole text as final text `end_silence` after the last
/// word. [`SttEngine::finish`] gives an utterance under way as final;
/// [`SttEngine::reset`] drops it.
#[derive(Debug, Clone)]
pub struct ScriptedStt {
    script: VecDeque<ScriptedUtterance>,
    word_every: usize,
    end_silence: usize,
    phase: Phase,
    /// Samples received in the current phase.
    in_phase: usize,
    accepted: usize,
    resets: usize,
}

impl ScriptedStt {
    /// A recognizer that will hear `script`, in order.
    ///
    /// # Panics
    ///
    /// When `word_every` or `end_silence` is zero or too long to count in
    /// samples: a test's mistake.
    #[must_use]
    pub fn new(
        script: Vec<ScriptedUtterance>,
        word_every: Duration,
        end_silence: Duration,
    ) -> Self {
        let samples = |duration: Duration| {
            samples_in(duration, SAMPLE_RATE)
                .filter(|&n| n > 0)
                .unwrap_or_else(|| panic!("{duration:?} is not a usable script duration"))
        };
        Self {
            script: script.into(),
            word_every: samples(word_every),
            end_silence: samples(end_silence),
            phase: Phase::Waiting,
            in_phase: 0,
            accepted: 0,
            resets: 0,
        }
    }

    /// Samples received since it was made.
    #[must_use]
    pub const fn accepted(&self) -> usize {
        self.accepted
    }

    /// How many times [`SttEngine::reset`] was called.
    #[must_use]
    pub const fn resets(&self) -> usize {
        self.resets
    }

    /// The utterances not yet given as final text, the current one first.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.script.len()
    }

    /// Samples the current phase lasts, `None` when the script is over.
    fn phase_len(&self) -> Option<usize> {
        let utterance = self.script.front()?;
        Some(match self.phase {
            Phase::Waiting => samples_in(utterance.silence_before, SAMPLE_RATE).unwrap_or(0),
            Phase::Speaking(_) => self.word_every,
            Phase::Ending => self.end_silence,
        })
    }

    /// Ends the current phase and returns the transcript it gives.
    fn advance(&mut self) -> Option<Transcript> {
        self.in_phase = 0;
        let utterance = self.script.front()?;
        let words = utterance.text.split_whitespace().count();
        let (next, given) = match self.phase {
            Phase::Waiting if words == 0 => (Phase::Ending, None),
            Phase::Waiting => (Phase::Speaking(1), Some(1)),
            Phase::Speaking(n) if n >= words => (Phase::Ending, None),
            Phase::Speaking(n) => (Phase::Speaking(n + 1), Some(n + 1)),
            Phase::Ending => {
                self.phase = Phase::Waiting;
                return self.script.pop_front().map(final_of);
            }
        };
        self.phase = next;
        given.map(|n| Transcript {
            text: first_words(&utterance.text, n),
            is_final: false,
            lang: utterance.lang,
        })
    }
}

fn first_words(text: &str, n: usize) -> String {
    text.split_whitespace()
        .take(n)
        .collect::<Vec<_>>()
        .join(" ")
}

fn final_of(utterance: ScriptedUtterance) -> Transcript {
    Transcript {
        text: utterance.text,
        is_final: true,
        lang: utterance.lang,
    }
}

impl SttEngine for ScriptedStt {
    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Transcript>, SttError> {
        self.accepted += samples.len();
        let mut left = samples.len();
        let mut out = Vec::new();
        while let Some(len) = self.phase_len() {
            let needed = len.saturating_sub(self.in_phase);
            if left < needed {
                self.in_phase += left;
                break;
            }
            left -= needed;
            out.extend(self.advance());
        }
        Ok(out)
    }

    fn finish(&mut self) -> Result<Vec<Transcript>, SttError> {
        let out = match self.phase {
            Phase::Waiting => Vec::new(),
            Phase::Speaking(_) | Phase::Ending => {
                self.script.pop_front().map(final_of).into_iter().collect()
            }
        };
        self.phase = Phase::Waiting;
        self.in_phase = 0;
        Ok(out)
    }

    fn reset(&mut self) {
        self.resets += 1;
        if self.phase != Phase::Waiting {
            self.script.pop_front();
        }
        self.phase = Phase::Waiting;
        self.in_phase = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: usize = SAMPLE_RATE as usize / 1_000;

    fn engine() -> ScriptedStt {
        ScriptedStt::new(
            vec![
                ScriptedUtterance {
                    text: "mets un minuteur".to_owned(),
                    lang: Some(Lang::Fr),
                    silence_before: Duration::from_millis(500),
                },
                ScriptedUtterance {
                    text: "thanks".to_owned(),
                    lang: Some(Lang::En),
                    silence_before: Duration::from_millis(200),
                },
            ],
            Duration::from_millis(300),
            Duration::from_millis(800),
        )
    }

    fn texts(transcripts: &[Transcript]) -> Vec<(&str, bool)> {
        transcripts
            .iter()
            .map(|t| (t.text.as_str(), t.is_final))
            .collect()
    }

    #[test]
    fn words_come_one_by_one_then_the_final_text_after_the_end_silence() {
        let mut stt = engine();
        assert_eq!(stt.accept(&vec![0.0; 499 * MS]).unwrap(), []);
        let first = stt.accept(&[0.0; MS]).unwrap();
        assert_eq!(texts(&first), [("mets", false)]);
        assert_eq!(first[0].lang, Some(Lang::Fr));
        let words = stt.accept(&vec![0.0; 600 * MS]).unwrap();
        assert_eq!(
            texts(&words),
            [("mets un", false), ("mets un minuteur", false)]
        );
        // The last word lasts 300 ms, then 800 ms of end silence.
        assert_eq!(stt.accept(&vec![0.0; 1_099 * MS]).unwrap(), []);
        let end = stt.accept(&[0.0; MS]).unwrap();
        assert_eq!(texts(&end), [("mets un minuteur", true)]);
        // One block may hold the whole next utterance.
        let next = stt.accept(&vec![0.0; 2_000 * MS]).unwrap();
        assert_eq!(texts(&next), [("thanks", false), ("thanks", true)]);
        assert_eq!(next[1].lang, Some(Lang::En));
        assert_eq!(stt.accept(&vec![0.0; 10_000 * MS]).unwrap(), []);
        assert_eq!(stt.accepted(), 14_200 * MS);
        assert_eq!(stt.remaining(), 0);
    }

    #[test]
    fn finish_gives_the_utterance_under_way_and_reset_drops_it() {
        let mut stt = engine();
        stt.accept(&vec![0.0; 900 * MS]).unwrap();
        assert_eq!(texts(&stt.finish().unwrap()), [("mets un minuteur", true)]);
        // The next utterance starts after its own silence, counted afresh.
        assert_eq!(stt.finish().unwrap(), []);
        let words = stt.accept(&vec![0.0; 200 * MS]).unwrap();
        assert_eq!(texts(&words), [("thanks", false)]);
        stt.reset();
        assert_eq!(stt.resets(), 1);
        assert_eq!(stt.remaining(), 0);
        assert_eq!(stt.finish().unwrap(), []);
    }

    #[test]
    fn a_reset_before_the_first_word_keeps_the_utterance() {
        let mut stt = engine();
        stt.accept(&vec![0.0; 400 * MS]).unwrap();
        stt.reset();
        // Its silence starts again from zero.
        assert_eq!(stt.accept(&vec![0.0; 400 * MS]).unwrap(), []);
        assert_eq!(
            texts(&stt.accept(&vec![0.0; 100 * MS]).unwrap()),
            [("mets", false)]
        );
    }
}
