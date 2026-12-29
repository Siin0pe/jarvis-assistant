//! A scripted speech recognizer, for the tests of the rest of the chain
//! (end of utterance, `voice.final`, the listening loop): it plays a script
//! of utterances against the amount of audio it is given, as a real engine
//! would, with no model.

use std::collections::VecDeque;
use std::time::Duration;

use jarvis_protocol::Lang;

use super::ports::{ShortStep, SttEngine, SttError, Transcript};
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
/// word. As a real engine, it gives no empty text: an utterance without
/// words gives nothing. [`SttEngine::finish`] gives the words heard so far
/// as final; [`SttEngine::reset`] drops them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptedStt {
    /// Each utterance with its `silence_before` in samples.
    script: VecDeque<(ScriptedUtterance, usize)>,
    word_every: usize,
    end_silence: usize,
    phase: Phase,
    /// Samples received in the current phase.
    in_phase: usize,
    accepted: usize,
    resets: usize,
    /// What each call of [`SttEngine::start_short`] hears, in order;
    /// an empty text is a take with no word.
    short_texts: VecDeque<String>,
    /// The length of each take given to [`SttEngine::start_short`].
    short_takes: Vec<usize>,
    /// The language each take was given with.
    short_langs: Vec<Lang>,
    /// The language the stream transcribes in, once given.
    lang: Option<Lang>,
    /// Whether the short takes fail, at the step that would end them.
    short_fails: bool,
    /// Steps each short take stays [`ShortStep::Pending`], as a real
    /// engine decodes a take a chunk per step.
    short_hold: usize,
    /// Steps left before the take under way is over, if one is.
    short_left: Option<usize>,
    /// Steps taken while a take was under way.
    short_steps: usize,
}

impl ScriptedStt {
    /// A recognizer that will hear `script`, in order.
    ///
    /// # Panics
    ///
    /// When `word_every` or `end_silence` is zero, or one of them or a
    /// `silence_before` is too long to count in samples: a test's mistake.
    #[must_use]
    pub fn new(
        script: Vec<ScriptedUtterance>,
        word_every: Duration,
        end_silence: Duration,
    ) -> Self {
        let samples = |duration: Duration| {
            samples_in(duration, SAMPLE_RATE)
                .unwrap_or_else(|| panic!("{duration:?} is too long for a script"))
        };
        let positive = |duration: Duration| match samples(duration) {
            0 => panic!("{duration:?} is too short for a script"),
            n => n,
        };
        Self {
            script: script
                .into_iter()
                .map(|utterance| {
                    let before = samples(utterance.silence_before);
                    (utterance, before)
                })
                .collect(),
            word_every: positive(word_every),
            end_silence: positive(end_silence),
            phase: Phase::Waiting,
            in_phase: 0,
            accepted: 0,
            resets: 0,
            short_texts: VecDeque::new(),
            short_takes: Vec::new(),
            short_langs: Vec::new(),
            lang: None,
            short_fails: false,
            short_hold: 0,
            short_left: None,
            short_steps: 0,
        }
    }

    /// What the next calls of [`SttEngine::start_short`] hear, in
    /// order: an empty text is a take with no word, as is a call past them.
    #[must_use]
    pub fn hearing_short(mut self, texts: &[&str]) -> Self {
        self.short_texts = texts.iter().map(|&text| text.to_owned()).collect();
        self
    }

    /// Keeps each short take [`ShortStep::Pending`] for `steps` calls of
    /// [`SttEngine::step_short`] before it is over: a transcription that
    /// holds, as the real one does for a chunk per step.
    #[must_use]
    pub const fn holding_short(mut self, steps: usize) -> Self {
        self.short_hold = steps;
        self
    }

    /// Makes every short take fail at the step that would end it (the
    /// first, unless [`holding_short`](Self::holding_short) holds it),
    /// after counting it.
    #[must_use]
    pub const fn failing_short(mut self) -> Self {
        self.short_fails = true;
        self
    }

    /// The length in samples of each take given to
    /// [`SttEngine::start_short`], in order.
    #[must_use]
    pub fn short_takes(&self) -> &[usize] {
        &self.short_takes
    }

    /// The language each take was given to [`SttEngine::start_short`]
    /// with, in order.
    #[must_use]
    pub fn short_langs(&self) -> &[Lang] {
        &self.short_langs
    }

    /// The language the stream transcribes in, as
    /// [`SttEngine::set_language`] last gave it.
    #[must_use]
    pub const fn lang(&self) -> Option<Lang> {
        self.lang
    }

    /// Calls of [`SttEngine::step_short`] while a take was under way.
    #[must_use]
    pub const fn short_steps(&self) -> usize {
        self.short_steps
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
        let (_, silence_before) = self.script.front()?;
        Some(match self.phase {
            Phase::Waiting => *silence_before,
            Phase::Speaking(_) => self.word_every,
            Phase::Ending => self.end_silence,
        })
    }

    /// Ends the current phase and returns the transcript it gives.
    fn advance(&mut self) -> Option<Transcript> {
        self.in_phase = 0;
        let (utterance, _) = self.script.front()?;
        let words = utterance.text.split_whitespace().count();
        let (next, given) = match self.phase {
            // No word: nothing to give, now or at the end.
            Phase::Waiting if words == 0 => {
                self.script.pop_front();
                return None;
            }
            Phase::Waiting => (Phase::Speaking(1), Some(1)),
            Phase::Speaking(n) if n >= words => (Phase::Ending, None),
            Phase::Speaking(n) => (Phase::Speaking(n + 1), Some(n + 1)),
            Phase::Ending => {
                self.phase = Phase::Waiting;
                return self.script.pop_front().map(|(done, _)| final_of(done));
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

impl ScriptedStt {
    /// Ends the utterance under way, if one started, and waits for the next.
    fn drop_current(&mut self) -> Option<ScriptedUtterance> {
        let started = self.phase != Phase::Waiting;
        self.phase = Phase::Waiting;
        self.in_phase = 0;
        started
            .then(|| self.script.pop_front().map(|(utterance, _)| utterance))
            .flatten()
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
        // The words heard so far, as a real engine decodes only the audio
        // it was given.
        let heard = match self.phase {
            Phase::Waiting => None,
            Phase::Speaking(n) => Some(n),
            Phase::Ending => Some(usize::MAX),
        };
        let out = heard
            .zip(self.drop_current())
            .map(|(n, done)| Transcript {
                text: first_words(&done.text, n),
                is_final: true,
                lang: done.lang,
            })
            .into_iter()
            .collect();
        Ok(out)
    }

    fn reset(&mut self) {
        self.resets += 1;
        self.drop_current();
        self.short_left = None;
    }

    fn set_language(&mut self, lang: Lang) {
        self.lang = Some(lang);
    }

    fn start_short(&mut self, take: &[f32], lang: Lang) {
        self.short_langs.push(lang);
        self.short_takes.push(take.len());
        self.short_left = Some(self.short_hold);
    }

    fn step_short(&mut self) -> Result<ShortStep, SttError> {
        let Some(left) = self.short_left else {
            return Ok(ShortStep::Done(None));
        };
        self.short_steps += 1;
        if let Some(next) = left.checked_sub(1) {
            self.short_left = Some(next);
            return Ok(ShortStep::Pending);
        }
        self.short_left = None;
        if self.short_fails {
            return Err(SttError::InvalidSettings {
                reason: "a scripted failure",
            });
        }
        Ok(ShortStep::Done(
            self.short_texts
                .pop_front()
                .filter(|text| !text.is_empty())
                .map(|text| Transcript {
                    text,
                    is_final: true,
                    lang: None,
                }),
        ))
    }

    fn cancel_short(&mut self) {
        self.short_left = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Duration, Lang, SAMPLE_RATE, ScriptedStt, ScriptedUtterance, SttEngine, Transcript,
    };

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
        // 500 ms of silence, then a word every 300 ms: two words heard.
        stt.accept(&vec![0.0; 900 * MS]).unwrap();
        assert_eq!(texts(&stt.finish().unwrap()), [("mets un", true)]);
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
    fn an_utterance_without_words_gives_no_text() {
        let utterance = |text: &str| ScriptedUtterance {
            text: text.to_owned(),
            lang: None,
            silence_before: Duration::from_millis(100),
        };
        let mut stt = ScriptedStt::new(
            vec![utterance(" "), utterance("oui")],
            Duration::from_millis(100),
            Duration::from_millis(100),
        );
        let out = stt.accept(&vec![0.0; 1_000 * MS]).unwrap();
        assert_eq!(texts(&out), [("oui", false), ("oui", true)]);
    }

    #[test]
    #[should_panic(expected = "too long for a script")]
    fn a_silence_too_long_to_count_is_refused() {
        drop(ScriptedStt::new(
            vec![ScriptedUtterance {
                text: "jamais".to_owned(),
                lang: None,
                silence_before: Duration::MAX,
            }],
            Duration::from_millis(100),
            Duration::from_millis(100),
        ));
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
