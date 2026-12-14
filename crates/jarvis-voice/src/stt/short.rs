//! A short word said alone, recovered when the stream gave no text for it.
//!
//! A word of one syllable said alone, « oui », « non » or « stop », often
//! comes out of the streaming model with no text: too little audio for its
//! chunk (Nemotron gives text for 4 of the 47 short-word clips). While Jarvis
//! speaks or waits for an answer, the [`Endpointer`](super::Endpointer)
//! keeps the last seconds of audio in a [`ShortTake`]; when speech ended
//! with no text, the speech is transcribed on its own
//! ([`SttEngine::start_short`]) and read as a [`ShortAnswer`], which
//! counts as the rule says ([`short_answer`]). At rest, the name said
//! alone often gives no text either: its take wakes Jarvis when one of
//! its copies reads as a call ([`name_said`]).

use std::collections::VecDeque;
use std::ops::{Range, RangeInclusive};
use std::time::Duration;

use jarvis_protocol::Lang;

use super::ports::{ShortStep, SttEngine, SttError, Transcript};
use crate::answer::{JarvisVoice, ShortAnswer};
use crate::vad::{SAMPLE_RATE, samples_in};
use crate::wake::Addressing;

/// The last audio kept: a short word, its margins and the wait for the end
/// of an utterance after it (1.05 s) fit.
const SHORT_TAKE_KEPT: Duration = Duration::from_secs(3);

/// How long the loud part of a take lasts when it is a short word: shorter
/// is a click, longer is no short word.
const SHORT_WORD: RangeInclusive<Duration> =
    Duration::from_millis(100)..=Duration::from_millis(1_500);

/// Amplitude, linear, above which a sample belongs to the word: about
/// -34 dBFS. The silence around the word is cut, so
/// the model hears the word and not the detector's margins.
const LOUD: f32 = 0.02;

/// Audio kept on each side of the loud part: its soft start and end (the
/// « s » of « stop », a nasal « n »). Cut at the loud part alone,
/// Nemotron gives no text for most French words of the short-word clips;
/// with 100 ms it hears 21 Supertonic clips of 24 instead of 8.
const MARGIN: Duration = Duration::from_millis(100);

/// The last 3 s of the audio given to the stream, with
/// their positions, to transcribe a short speech again on its own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShortTake {
    /// The last samples, [`SHORT_TAKE_KEPT`] at most.
    audio: VecDeque<f32>,
    /// Position after the last sample kept.
    end: u64,
}

impl ShortTake {
    /// Forgets the audio kept.
    pub fn clear(&mut self) {
        self.audio.clear();
    }

    /// Keeps `samples`, given to the stream too, whose last one ends at
    /// position `end`. Audio that does not follow the audio kept (a gap,
    /// after a silence the stream was not fed) replaces it.
    pub fn push(&mut self, samples: &[f32], end: u64) {
        let start = end.saturating_sub(samples.len() as u64);
        if start != self.end {
            self.audio.clear();
        }
        self.end = end;
        let kept = samples_in(SHORT_TAKE_KEPT, SAMPLE_RATE).unwrap_or(0);
        let samples = &samples[samples.len().saturating_sub(kept)..];
        let overflow = (self.audio.len() + samples.len()).saturating_sub(kept);
        self.audio.drain(..overflow);
        self.audio.extend(samples);
    }

    /// The speech between the positions `speech`, cut to its loud part and
    /// 100 ms on each side, when that part lasts as a short word: the
    /// take to transcribe on its own ([`SttEngine::start_short`]). Only the
    /// speech is read, so sound before it (Jarvis's echo) cannot make it
    /// look long.
    ///
    /// Call it for speech the stream gave no text for, only while Jarvis
    /// speaks or waits for an answer (the card, the follow-up window), or
    /// listens for his name at rest: elsewhere a short word is nothing.
    pub fn word(&mut self, speech: Range<u64>) -> Option<&[f32]> {
        let margin = margin_samples() as u64;
        let first = self.end.saturating_sub(self.audio.len() as u64);
        let index = |position: u64| {
            usize::try_from(position.clamp(first, self.end) - first).unwrap_or(usize::MAX)
        };
        let from = index(speech.start.saturating_sub(margin));
        let to = index(speech.end.saturating_add(margin));
        self.audio
            .make_contiguous()
            .get(from..to)
            .and_then(short_word)
    }
}

/// Pieces of a take decoded in the block that starts it while Jarvis speaks:
/// a short word's first try is 3 chunks of the model. His echo gives the
/// stream text a moment later, which ends the utterance and drops a take
/// still under way, and at a piece per block the « stop » came after the end
/// of the answer. The microphone's ring holds 4 s meanwhile: a
/// take longer than a short word, or a loaded machine, can pass that and
/// lose audio. A « oui » or « non » decoded while the voice ends is read as
/// said over it, and does not count.
const SPEAKING_PIECES: usize = 3;

/// What a short word said alone is listened for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortWord {
    /// An answer to Jarvis, while his voice is as it says: « stop »,
    /// « oui », « non ».
    Answer(JarvisVoice),
    /// His name, at rest: « Jarvis » said alone wakes him.
    Name,
}

/// The word a take of the name gives as its `voice.final`, read again as
/// a call by the listening thread.
const NAME: &str = "Jarvis";

/// Whether a take's `text` says the name: the take is given to the model
/// several times, so each copy, cut at its punctuation, is read alone, and
/// one read as a call ([`Addressing`]) is enough. The whole take is never
/// read: the comma between two copies is no comma after a call.
fn name_said(text: &str) -> bool {
    text.split([',', '.', '!', '?', ';'])
        .any(|copy| matches!(Addressing::read(copy), Addressing::Call { .. }))
}

/// The short answer `transcript` says, if that answer counts while the
/// voice is as `voice` says, read in `lang`, the user's language setting,
/// which the take is transcribed in.
fn short_answer(transcript: &Transcript, lang: Lang, voice: JarvisVoice) -> Option<ShortAnswer> {
    ShortAnswer::read(&transcript.text, lang).filter(|answer| answer.counts(voice))
}

/// Short words recovered as [`ShortWord`] says: the last audio,
/// and the take being transcribed, a chunk per block of the stream, so the
/// listening thread never waits for it, but for the first ones
/// while Jarvis speaks ([`SPEAKING_PIECES`]).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ShortRecovery {
    word: ShortWord,
    take: ShortTake,
    /// While a take is transcribed: where its speech ended.
    speech_end: Option<u64>,
}

/// A short word recovered: what it says, and where its speech ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Recovered {
    /// The word its `voice.final` carries ([`ShortAnswer::word_heard`], or
    /// the name).
    pub(super) word: &'static str,
    pub(super) speech_end: u64,
}

impl ShortRecovery {
    pub(super) fn new(word: ShortWord) -> Self {
        Self {
            word,
            take: ShortTake::default(),
            speech_end: None,
        }
    }

    /// What a take is read as once it is over, even when it changed while
    /// the take was transcribed.
    pub(super) const fn set_word(&mut self, word: ShortWord) {
        self.word = word;
    }

    /// Pieces to decode in the block that starts a take: one as the
    /// stream's own, or [`SPEAKING_PIECES`] while Jarvis speaks.
    pub(super) const fn pieces_at_start(&self) -> usize {
        match self.word {
            ShortWord::Answer(JarvisVoice::Speaking) => SPEAKING_PIECES,
            ShortWord::Answer(JarvisVoice::Finished) | ShortWord::Name => 1,
        }
    }

    /// Keeps `samples`, given to the stream too: see [`ShortTake::push`].
    pub(super) fn push(&mut self, samples: &[f32], end: u64) {
        self.take.push(samples, end);
    }

    /// Forgets the audio kept and the take under way, when the engine
    /// dropped it too ([`SttEngine::reset`]).
    pub(super) fn clear(&mut self) {
        self.take.clear();
        self.speech_end = None;
    }

    /// Whether a take is being transcribed.
    pub(super) const fn under_way(&self) -> bool {
        self.speech_end.is_some()
    }

    /// Starts transcribing the speech between the positions `speech` on
    /// its own, in the user's language `lang`, when it lasts as a short
    /// word ([`ShortTake::word`]).
    pub(super) fn start(
        &mut self,
        engine: &mut (impl SttEngine + ?Sized),
        speech: Range<u64>,
        lang: Lang,
    ) {
        let end = speech.end;
        if let Some(word) = self.take.word(speech) {
            engine.start_short(word, lang);
            self.speech_end = Some(end);
        }
    }

    /// Drops the take under way, if any.
    pub(super) fn cancel(&mut self, engine: &mut (impl SttEngine + ?Sized)) {
        if self.speech_end.take().is_some() {
            engine.cancel_short();
        }
    }

    /// Decodes one more chunk of the take under way ([`SttEngine::step_short`]),
    /// and reads its text in `lang` once it is over: the answer it says, if
    /// one counts. `None` while it goes on, or with no take under way.
    ///
    /// # Errors
    ///
    /// When the engine fails; the take is then dropped.
    pub(super) fn step(
        &mut self,
        engine: &mut (impl SttEngine + ?Sized),
        lang: Lang,
    ) -> Result<Option<Recovered>, SttError> {
        let Some(speech_end) = self.speech_end else {
            return Ok(None);
        };
        let heard = match engine.step_short() {
            Ok(ShortStep::Pending) => return Ok(None),
            Ok(ShortStep::Done(heard)) => heard,
            Err(error) => {
                self.speech_end = None;
                return Err(error);
            }
        };
        self.speech_end = None;
        let word = self.word;
        Ok(heard.and_then(|heard| {
            let word = match word {
                ShortWord::Answer(voice) => {
                    short_answer(&heard, lang, voice)?.word_heard(&heard.text, lang)
                }
                ShortWord::Name => name_said(&heard.text).then_some(NAME)?,
            };
            Some(Recovered { word, speech_end })
        }))
    }
}

/// [`MARGIN`] in samples.
fn margin_samples() -> usize {
    samples_in(MARGIN, SAMPLE_RATE).unwrap_or(0)
}

/// The loud part of `audio` with [`MARGIN`] on each side, when the loud
/// part lasts as a short word.
fn short_word(audio: &[f32]) -> Option<&[f32]> {
    let loud = |x: &f32| x.abs() > LOUD;
    let start = audio.iter().position(loud)?;
    let end = audio.iter().rposition(loud)? + 1;
    let shortest = samples_in(*SHORT_WORD.start(), SAMPLE_RATE)?;
    let longest = samples_in(*SHORT_WORD.end(), SAMPLE_RATE)?;
    let margin = margin_samples();
    (shortest..=longest)
        .contains(&(end - start))
        .then(|| &audio[start.saturating_sub(margin)..(end + margin).min(audio.len())])
}

#[cfg(test)]
mod tests;
