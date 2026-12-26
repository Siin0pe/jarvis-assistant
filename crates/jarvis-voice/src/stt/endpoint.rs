//! The end of an utterance: when the user stopped speaking, and what
//! `voice.final` carries.
//!
//! The [`Endpointer`] owns the speech recognizer of the listening thread. It
//! reads the speech starts and ends of the [`SpeechDetector`](crate::SpeechDetector)
//! and the transcripts of the [`SttEngine`], and decides with the silences
//! the transcription bench chose ([ADR-0034]) when the request is over: a
//! pause shorter than [`EndpointSettings::end_silence`] in the middle of a
//! question does not end it. At the end it flushes the recognizer, so the
//! last words come at once instead of waiting for the model's next chunk
//! (lead 2 of `docs/research/s2-voice-chain.md`).
//!
//! While Jarvis speaks or waits for an answer, or listens for his name
//! ([`Endpointer::recover_short_words`]), speech that ends with no text is
//! transcribed again on its own ([`ShortTake`](super::ShortTake)) when an utterance with text
//! would end: « oui », « non », « stop » or the name said alone gives its
//! `voice.final`. The take is decoded a chunk per block while the
//! stream goes on, so the listening thread never waits for it, but
//! for its first 3 chunks while Jarvis speaks.
//!
//! [ADR-0034]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0034-voice-models.md

use std::time::Duration;

use jarvis_protocol::{Lang, VoiceEvent};
use tracing::debug;

use self::state::{Limits, Utterance};
use super::model::TransducerSettings;
use super::ports::{SttEngine, SttError};
use super::short::{Recovered, ShortRecovery, ShortWord};
use crate::silero::SileroVadSettings;
use crate::speech::SpeechEvent;
use crate::vad::{SAMPLE_RATE, samples_in};

/// The silences that end an utterance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EndpointSettings {
    /// Silence after speech with text that ends the utterance.
    pub end_silence: Duration,
    /// Silence that drops an utterance in which nothing was recognized: a
    /// cough, a noise.
    pub silence_without_text: Duration,
    /// Longest utterance, counted from its first speech: longer speech is
    /// sent as it is, cut where it stands.
    pub max_utterance: Duration,
    /// Silence the speech detector waits for before it reports an end: the
    /// speech itself ended this long before
    /// [`SpeechEvent::End`]'s position. The detector's `min_silence`.
    pub detector_silence: Duration,
    /// Speech the detector waits for before it reports a start: speech that
    /// resumes after a pause is known only this long after it resumed. The
    /// end waits for it on top of `end_silence`, or a pause just shorter
    /// than `end_silence` would cut the sentence before the detector says
    /// the user went on. The detector's `min_speech`.
    pub detector_start: Duration,
}

impl EndpointSettings {
    /// The values of [ADR-0034] point 1, the bench's: 800 ms of
    /// silence end an utterance, 2.4 s drop one without text, 20 s at
    /// most; the same as the recognizer's own rules
    /// ([`TransducerSettings::NEMOTRON`]). The detector's delays come from
    /// the settings it runs with: with [ADR-0033]'s, it reports an end after
    /// 500 ms of silence and a start after 250 ms of speech, so
    /// `voice.final` comes 1.05 s after the end of speech, which it
    /// carries.
    ///
    /// [ADR-0033]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0033-silero-vad-v6.md
    /// [ADR-0034]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0034-voice-models.md
    #[must_use]
    pub const fn with_detector(detector: &SileroVadSettings) -> Self {
        Self {
            end_silence: TransducerSettings::NEMOTRON.end_silence,
            silence_without_text: TransducerSettings::NEMOTRON.silence_without_text,
            max_utterance: TransducerSettings::NEMOTRON.max_utterance,
            detector_silence: detector.min_silence,
            detector_start: detector.min_speech,
        }
    }

    /// The settings in samples.
    fn in_samples(&self) -> Result<Limits, SttError> {
        if self.end_silence.is_zero() || self.silence_without_text.is_zero() {
            return Err(SttError::InvalidSettings {
                reason: "end_silence and silence_without_text must be longer than zero",
            });
        }
        if self.max_utterance <= self.end_silence {
            return Err(SttError::InvalidSettings {
                reason: "max_utterance must be longer than end_silence",
            });
        }
        let samples = |duration: Duration| {
            samples_in(duration, SAMPLE_RATE)
                .map(|n| n as u64)
                .ok_or(SttError::InvalidSettings {
                    reason: "an endpoint duration is too long",
                })
        };
        Ok(Limits {
            end_wait: samples(self.end_silence.saturating_add(self.detector_start))?,
            silence_without_text: samples(self.silence_without_text)?,
            max_utterance: samples(self.max_utterance)?,
            detector_silence: samples(self.detector_silence)?,
            detector_start: samples(self.detector_start)?,
        })
    }
}

/// One block of the microphone's audio, as the listening thread read it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block<'a> {
    /// The samples, at [`SAMPLE_RATE`], mono.
    pub samples: &'a [f32],
    /// The speech starts and ends the detector found in them, in order.
    pub speech: &'a [SpeechEvent],
    /// Position after the block's last sample, counted as the detector
    /// counts ([`AudioHistory::received`](crate::AudioHistory::received)).
    pub end: u64,
    /// When the block was read, in milliseconds since the Unix epoch, from
    /// the listening thread's clock: the instant of its last sample. The
    /// instant of any other sample is counted back from it.
    pub read_at_ms: u64,
}

/// How an utterance ends.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ending {
    /// Sent, its speech ended at this position: silence after its text, or
    /// cut at its longest length.
    Close(u64),
    /// Silence and no text: dropped.
    Nothing,
    /// No text, the same silence as [`Ending::Close`] after its speech,
    /// which lies between these positions: its speech is transcribed again
    /// on its own, a short answer said alone.
    Short(std::ops::Range<u64>),
}

/// Decides the end of each utterance and gives its `voice.final`.
///
/// Feed it every block of audio the listening thread reads while it
/// listens ([`Endpointer::accept`]); at rest, feed it nothing (ENF-02).
pub struct Endpointer<E> {
    engine: E,
    limits: Limits,
    /// The user's language setting: the engine transcribes in it, and
    /// every `voice.final` carries it.
    lang: Lang,
    utterance: Utterance,
    /// Whether the next block opens a new stream: at the start and after a
    /// [`reset`](Endpointer::reset).
    fresh: bool,
    /// While short answers are recovered: the voice, the last audio and
    /// the take being transcribed.
    answers: Option<ShortRecovery>,
}

impl<E> std::fmt::Debug for Endpointer<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Endpointer")
            // Not the utterance: its text is the user's words, never logged.
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

impl<E: SttEngine> Endpointer<E> {
    /// An endpointer feeding `engine`, which transcribes in `lang`, the
    /// user's language setting.
    ///
    /// # Errors
    ///
    /// [`SttError::InvalidSettings`] when a silence is zero or
    /// `max_utterance` is not longer than `end_silence`.
    pub fn new(mut engine: E, settings: &EndpointSettings, lang: Lang) -> Result<Self, SttError> {
        let limits = settings.in_samples()?;
        engine.set_language(lang);
        Ok(Self {
            engine,
            limits,
            lang,
            utterance: Utterance::default(),
            fresh: true,
            answers: None,
        })
    }

    /// The user's language setting (`CoreSettings::language`) changed: the
    /// engine transcribes in it, short answers included, and the next
    /// `voice.final` carries it.
    pub fn set_language(&mut self, lang: Lang) {
        self.lang = lang;
        self.engine.set_language(lang);
    }

    /// The engine's second pass over `audio`, a whole utterance that has
    /// ended, in the user's language ([`SttEngine::retranscribe`]).
    pub fn retranscribe(&mut self, audio: &[f32]) -> Option<String> {
        self.engine.retranscribe(audio, self.lang)
    }

    /// Recovers short words said alone, as `word` says: speech that ends
    /// with no text is transcribed again on its own, and gives
    /// `voice.final` with the word it says when that word counts (« stop »
    /// while Jarvis speaks; « oui », « non » and « stop » once he has
    /// finished; the name at rest). `None` stops it, and keeps no audio:
    /// call it with `None` when Jarvis neither speaks, waits for an answer
    /// (the « Je continue ? » card, the follow-up window) nor listens for
    /// his name; a take being transcribed is then dropped. A take
    /// transcribed while `word` changes is read as it is once it is over.
    pub fn recover_short_words(&mut self, word: Option<ShortWord>) {
        match (word, &mut self.answers) {
            (Some(word), Some(answers)) => answers.set_word(word),
            (Some(word), answers) => *answers = Some(ShortRecovery::new(word)),
            (None, answers) => {
                if let Some(mut stopped) = answers.take() {
                    stopped.cancel(&mut self.engine);
                }
            }
        }
    }

    /// Drops the utterance under way and the recognizer's audio: call it
    /// before feeding again after a silence it was not fed (the wake word,
    /// a new turn of a conversation), so an earlier sentence cannot leak
    /// into the new one. The next block opens a new utterance.
    pub fn reset(&mut self) {
        self.engine.reset();
        self.utterance = Utterance::default();
        if let Some(answers) = &mut self.answers {
            answers.clear();
        }
        self.fresh = true;
    }

    /// Where the text of the utterance under way last changed (a position
    /// counted as [`Block::end`]), `None` before its first word: the
    /// listening thread reads [`heard`](Self::heard) again only when it
    /// moves (barge-in).
    #[must_use]
    pub const fn heard_at(&self) -> Option<u64> {
        self.utterance.text_at
    }

    /// The text of the utterance under way so far: its final pieces, then
    /// the partial text that follows them.
    #[must_use]
    pub fn heard(&self) -> String {
        self.utterance.text()
    }

    /// Whether a short take is being transcribed: its text comes
    /// in a later block, so the caller keeps feeding blocks, silence
    /// included, until it is over.
    #[must_use]
    pub fn recovering(&self) -> bool {
        self.answers.as_ref().is_some_and(ShortRecovery::under_way)
    }

    /// The recognizer it feeds.
    #[must_use]
    pub const fn engine(&self) -> &E {
        &self.engine
    }

    /// Feeds a block to the recognizer, and returns `voice.final` when the
    /// utterance ended in it.
    ///
    /// # Errors
    ///
    /// When the recognizer fails; the utterance and the recognizer's audio
    /// are then dropped.
    pub fn accept(&mut self, block: &Block<'_>) -> Result<Option<VoiceEvent>, SttError> {
        if std::mem::take(&mut self.fresh) {
            let opened = block.end.saturating_sub(block.samples.len() as u64);
            self.utterance.opened = opened;
        }
        let transcripts = match self.engine.accept(block.samples) {
            Ok(transcripts) => transcripts,
            Err(error) => {
                self.engine.reset();
                if let Some(answers) = &mut self.answers {
                    answers.clear();
                }
                self.reopen(block.end);
                return Err(error);
            }
        };
        if let Some(answers) = &mut self.answers {
            answers.push(block.samples, block.end);
        }
        for transcript in transcripts {
            self.utterance.take(transcript, block.end);
        }
        for &event in block.speech {
            self.utterance.hear(event, &self.limits);
        }
        if let Some(given) = self.step_recovery(block) {
            return given;
        }
        let recovering = self.recovering();
        if !recovering {
            self.utterance.retry_resumed();
        }
        match self.ending(block.end) {
            // A request the stream heard ends: a take still under way is
            // dropped with the stream (`finish`).
            Some(Ending::Close(end)) => {
                if let Some(answers) = &mut self.answers {
                    answers.cancel(&mut self.engine);
                }
                self.close(end, block).map(Some)
            }
            // The take decides first: the utterance stays as it is.
            _ if recovering => Ok(None),
            None => Ok(None),
            // The recognizer keeps its audio: it gave no text that could
            // leak, and a reset would drop the audio it has not decoded
            // yet, which may hold the start of a request the detector has
            // not noticed (up to a 1.12 s chunk). Its own rule ends its
            // silences.
            Some(Ending::Nothing) => {
                debug!("utterance without text dropped");
                self.reopen(block.end);
                Ok(None)
            }
            Some(Ending::Short(speech)) => {
                self.utterance.short_tried = true;
                let Some(answers) = &mut self.answers else {
                    return Ok(None);
                };
                // One chunk in this block, as the stream's would be, or
                // more while Jarvis speaks.
                let pieces = answers.pieces_at_start();
                answers.start(&mut self.engine, speech, self.lang);
                for _ in 0..pieces {
                    if let Some(given) = self.step_recovery(block) {
                        return given;
                    }
                }
                Ok(None)
            }
        }
    }

    /// Decodes one more chunk of the short take under way, and gives the
    /// short answer it says once it is over: in the block that ends it, so
    /// a « stop » cuts the voice as soon as its text is known (§6.2).
    /// `None` while the take goes on, or when it gave no answer.
    ///
    /// Speech heard meanwhile does not drop the take: a cough or an echo
    /// would otherwise cancel a « stop ». A request the stream heard
    /// meanwhile wins over the answer (« non… mets plutôt un minuteur »),
    /// and its text is kept.
    fn step_recovery(&mut self, block: &Block<'_>) -> Option<Result<Option<VoiceEvent>, SttError>> {
        let answers = self.answers.as_mut()?;
        let lang = self.lang;
        let (word, end) = match answers.step(&mut self.engine, lang) {
            Ok(None) => return None,
            Ok(Some(_)) if self.utterance.has_text() => return None,
            Ok(Some(Recovered {
                word, speech_end, ..
            })) => (word, speech_end),
            Err(error) => {
                // As for any error of the engine: the stream holds the
                // same word, never let it come later.
                self.engine.reset();
                self.reopen(block.end);
                return Some(Err(error));
            }
        };
        let start = self.utterance.start.unwrap_or(end);
        // The stream holds the same word, not decoded yet: dropped, or its
        // text would come later as a second `voice.final`.
        self.engine.reset();
        self.reopen(block.end);
        Some(Ok(Some(VoiceEvent::Final {
            text: word.to_owned(),
            lang,
            speech_start_ms: Some(ms_at(start, block)),
            speech_end_ms: ms_at(end, block),
        })))
    }

    /// Whether the utterance under way ends at `now`.
    fn ending(&self, now: u64) -> Option<Ending> {
        let u = &self.utterance;
        if let Some(start) = u.start
            && now.saturating_sub(start) >= self.limits.max_utterance
            && u.has_text()
        {
            let end = if u.speaking {
                now
            } else {
                u.speech_end.unwrap_or(now)
            };
            debug!("utterance cut at its longest length");
            return Some(Ending::Close(end));
        }
        if u.speaking {
            return None;
        }
        if u.has_text() {
            // Without a speech end from the detector, the text's last change.
            let end = u.speech_end.or(u.text_at)?;
            (now.saturating_sub(end) >= self.limits.end_wait).then_some(Ending::Close(end))
        } else {
            // A short answer waits as long as a request would: speech that
            // goes on after a pause (« non… mets plutôt un minuteur ») is one
            // utterance, never an answer cut off.
            if self.answers.is_some()
                && !u.short_tried
                && let (Some(start), Some(end)) = (u.start, u.speech_end)
                && now.saturating_sub(end) >= self.limits.end_wait
            {
                return Some(Ending::Short(start..end));
            }
            let since = u.speech_end.unwrap_or(u.opened);
            (now.saturating_sub(since) >= self.limits.silence_without_text)
                .then_some(Ending::Nothing)
        }
    }

    /// The audio stops at `end`, read at `read_at_ms` (the push-to-talk
    /// key was released): closes the utterance under way at once, its
    /// speech ending where the audio stopped, and gives its `voice.final`
    /// when the recognizer heard words in it, the last ones included. The
    /// next block opens a new utterance.
    ///
    /// # Errors
    ///
    /// The engine's error; the utterance is then dropped.
    pub fn finish(&mut self, end: u64, read_at_ms: u64) -> Result<Option<VoiceEvent>, SttError> {
        if self.fresh || self.utterance.start.is_none() {
            // No speech was fed: nothing to say.
            self.reset();
            return Ok(None);
        }
        self.utterance.speaking = false;
        let block = Block {
            samples: &[],
            speech: &[],
            end,
            read_at_ms,
        };
        let closed = self
            .close_on_silence(end)
            .and_then(|()| self.close(end, &block));
        self.reset();
        match closed? {
            VoiceEvent::Final { text, .. } if text.is_empty() => Ok(None),
            event => Ok(Some(event)),
        }
    }

    /// Flushes the recognizer and gives the utterance's `voice.final`. The
    /// utterance has text, but for [`finish`](Self::finish), whose caller
    /// drops an empty one.
    fn close(&mut self, end: u64, block: &Block<'_>) -> Result<VoiceEvent, SttError> {
        let flushed = self.engine.finish();
        let next = Utterance::opened_at(block.end, self.utterance.speaking);
        let mut utterance = std::mem::replace(&mut self.utterance, next);
        let flushed = match flushed {
            Ok(flushed) => flushed,
            Err(error) => {
                // Its stream may be half flushed: never let it reach the
                // next utterance.
                self.engine.reset();
                return Err(error);
            }
        };
        for transcript in flushed {
            utterance.take(transcript, block.end);
        }
        Ok(VoiceEvent::Final {
            text: utterance.text(),
            lang: self.lang,
            speech_start_ms: Some(ms_at(utterance.start.unwrap_or(end), block)),
            speech_end_ms: ms_at(end, block),
        })
    }

    /// Opens the next utterance at `position`.
    fn reopen(&mut self, position: u64) {
        self.utterance = Utterance::opened_at(position, self.utterance.speaking);
    }
}

/// The instant of the sample at `position`, on the clock of `block`.
fn ms_at(position: u64, block: &Block<'_>) -> jarvis_protocol::Timestamp {
    // Samples are 1/16 ms: count back from the block's last sample.
    let before_ms = block.end.saturating_sub(position) * 1_000 / u64::from(SAMPLE_RATE);
    jarvis_protocol::Timestamp::new(block.read_at_ms.saturating_sub(before_ms))
}

mod cut;
#[cfg(test)]
mod short_tests;
mod state;
#[cfg(test)]
mod tests;
