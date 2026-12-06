//! The end of an utterance: when the user stopped speaking, and what
//! `voice.final` carries (JAR-97).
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
//! While Jarvis speaks or waits for an answer
//! ([`Endpointer::recover_short_answers`]), speech that ends with no text is
//! transcribed again on its own ([`ShortTake`]) when an utterance with text
//! would end: « oui », « non » or « stop » said alone gives its
//! `voice.final` (JAR-98).
//!
//! [ADR-0034]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0034-voice-models.md

use std::time::Duration;

use jarvis_protocol::{Lang, VoiceEvent};
use tracing::debug;

use super::language::LanguageGuess;
use super::model::TransducerSettings;
use super::ports::{SttEngine, SttError, Transcript};
use super::short::ShortTake;
use crate::answer::JarvisVoice;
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
    /// The values of [ADR-0034] point 1, the bench's (JAR-85): 800 ms of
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
            end_wait: samples(self.end_silence + self.detector_start)?,
            silence_without_text: samples(self.silence_without_text)?,
            max_utterance: samples(self.max_utterance)?,
            detector_silence: samples(self.detector_silence)?,
            detector_start: samples(self.detector_start)?,
        })
    }
}

/// [`EndpointSettings`] in samples at [`SAMPLE_RATE`].
#[derive(Debug, Clone, Copy)]
struct Limits {
    /// `end_silence`, then `detector_start` for a start not yet reported.
    end_wait: u64,
    silence_without_text: u64,
    max_utterance: u64,
    detector_silence: u64,
    detector_start: u64,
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

/// The utterance under way.
#[derive(Debug, Clone, Default)]
struct Utterance {
    /// Where its first speech starts, once the detector heard one.
    start: Option<u64>,
    /// Where the audio fed for it started: after the previous utterance.
    opened: u64,
    /// Whether the detector hears speech.
    speaking: bool,
    /// Where the last speech ended, the detector's own silence taken off.
    speech_end: Option<u64>,
    /// Where the text last changed.
    text_at: Option<u64>,
    /// Final texts the recognizer gave, in order. Its own endpoint rules
    /// (sherpa-onnx's, with the same silences) may end a segment in a pause
    /// the speech detector does not count as an end, so a final transcript
    /// is a segment here, joined to the next one.
    finals: Vec<String>,
    /// The partial text after them.
    partial: String,
    /// The last language the recognizer gave.
    lang: Option<Lang>,
    /// Whether its speech was already transcribed again on its own.
    short_tried: bool,
}

impl Utterance {
    fn opened_at(position: u64, speaking: bool) -> Self {
        Self {
            start: speaking.then_some(position),
            opened: position,
            speaking,
            ..Self::default()
        }
    }

    fn has_text(&self) -> bool {
        !self.finals.is_empty() || !self.partial.is_empty()
    }

    fn take(&mut self, transcript: Transcript, at: u64) {
        if transcript.lang.is_some() {
            self.lang = transcript.lang;
        }
        if transcript.text.is_empty() {
            return;
        }
        self.text_at = Some(at);
        if transcript.is_final {
            self.partial.clear();
            self.finals.push(transcript.text);
        } else {
            self.partial = transcript.text;
        }
    }

    fn hear(&mut self, event: SpeechEvent, limits: &Limits) {
        match event {
            // `from` reaches `pre_speech` back for the audio; the speech
            // itself began about `min_speech` before it was noticed.
            SpeechEvent::Start { detected_at, .. } => {
                self.speaking = true;
                self.start.get_or_insert(
                    detected_at
                        .saturating_sub(limits.detector_start)
                        .max(self.opened),
                );
            }
            SpeechEvent::End { at } => {
                self.speaking = false;
                let start = self.start.unwrap_or(self.opened);
                self.speech_end = Some(at.saturating_sub(limits.detector_silence).max(start));
            }
        }
    }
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
    language: LanguageGuess,
    utterance: Utterance,
    /// Whether the next block opens a new stream: at the start and after a
    /// [`reset`](Endpointer::reset).
    fresh: bool,
    /// While short answers are recovered: the voice, and the last audio.
    answers: Option<(JarvisVoice, ShortTake)>,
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
    /// An endpointer feeding `engine`. `fallback` is the language given to
    /// a text that tells none: the user's language setting.
    ///
    /// # Errors
    ///
    /// [`SttError::InvalidSettings`] when a silence is zero or
    /// `max_utterance` is not longer than `end_silence`.
    pub fn new(engine: E, settings: &EndpointSettings, fallback: Lang) -> Result<Self, SttError> {
        Ok(Self {
            engine,
            limits: settings.in_samples()?,
            language: LanguageGuess::new(fallback),
            utterance: Utterance::default(),
            fresh: true,
            answers: None,
        })
    }

    /// Recovers short answers said alone while the voice is as `voice`
    /// says: speech that ends with no text is transcribed again on its own,
    /// and gives `voice.final` with the answer's word when it says one that
    /// counts (« stop » while Jarvis speaks; « oui », « non » and « stop »
    /// once he has finished). `None` stops it, and keeps no audio: call it
    /// with `None` when Jarvis neither speaks nor waits for an answer (the
    /// « Je continue ? » card, the follow-up window).
    pub fn recover_short_answers(&mut self, voice: Option<JarvisVoice>) {
        match (voice, &mut self.answers) {
            (Some(voice), Some((current, _))) => *current = voice,
            (voice, answers) => *answers = voice.map(|voice| (voice, ShortTake::default())),
        }
    }

    /// Drops the utterance under way and the recognizer's audio: call it
    /// before feeding again after a silence it was not fed (the wake word,
    /// a new turn of a conversation), so an earlier sentence cannot leak
    /// into the new one. The next block opens a new utterance.
    pub fn reset(&mut self) {
        self.engine.reset();
        self.utterance = Utterance::default();
        if let Some((_, short)) = &mut self.answers {
            short.clear();
        }
        self.fresh = true;
    }

    /// Where the text of the utterance under way last changed (a position
    /// counted as [`Block::end`]), `None` before its first word: the
    /// listening thread reads [`heard`](Self::heard) again only when it
    /// moves (barge-in, JAR-111).
    #[must_use]
    pub const fn heard_at(&self) -> Option<u64> {
        self.utterance.text_at
    }

    /// The text of the utterance under way so far: its final pieces, then
    /// the partial text that follows them.
    #[must_use]
    pub fn heard(&self) -> String {
        let u = &self.utterance;
        let mut text = u.finals.join(" ");
        if !u.partial.is_empty() {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&u.partial);
        }
        text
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
                self.reopen(block.end);
                return Err(error);
            }
        };
        if let Some((_, short)) = &mut self.answers {
            short.push(block.samples, block.end);
        }
        for transcript in transcripts {
            self.utterance.take(transcript, block.end);
        }
        for &event in block.speech {
            self.utterance.hear(event, &self.limits);
        }
        match self.ending(block.end) {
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
            Some(Ending::Close(end)) => self.close(end, block).map(Some),
            Some(Ending::Short(speech)) => self.recover_short(speech, block),
        }
    }

    /// The speech between the positions `speech` gave no text: transcribes
    /// it again on its own and gives the short answer it says.
    fn recover_short(
        &mut self,
        speech: std::ops::Range<u64>,
        block: &Block<'_>,
    ) -> Result<Option<VoiceEvent>, SttError> {
        let Some((voice, short)) = &mut self.answers else {
            return Ok(None);
        };
        self.utterance.short_tried = true;
        let lang = self.language.fallback();
        let end = speech.end;
        let answer = match short.recover(&mut self.engine, *voice, lang, speech) {
            Ok(None) => return Ok(None),
            answer => answer,
        };
        // The stream holds the same word, not decoded yet: dropped, or its
        // text would come later as a second `voice.final`. After a failure
        // too, as for any error of the engine.
        self.engine.reset();
        self.reopen(block.end);
        let Some(answer) = answer? else {
            return Ok(None);
        };
        Ok(Some(VoiceEvent::Final {
            text: answer.word(lang).to_owned(),
            lang,
            speech_end_ms: ms_at(end, block),
        }))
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
    /// when the recognizer heard words in it. The next block opens a new
    /// utterance.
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
        let closed = self.close(end, &block);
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
        if !utterance.partial.is_empty() {
            utterance.finals.push(utterance.partial);
        }
        let text = utterance.finals.join(" ");
        let lang = utterance.lang.unwrap_or_else(|| self.language.of(&text));
        Ok(VoiceEvent::Final {
            text,
            lang,
            speech_end_ms: ms_at(end, block),
        })
    }

    /// Opens the next utterance at `position`.
    fn reopen(&mut self, position: u64) {
        self.utterance = Utterance::opened_at(position, self.utterance.speaking);
    }
}

/// The instant of the sample at `position`, on the clock of `block`.
fn ms_at(position: u64, block: &Block<'_>) -> u64 {
    // Samples are 1/16 ms: count back from the block's last sample.
    let before_ms = block.end.saturating_sub(position) * 1_000 / u64::from(SAMPLE_RATE);
    block.read_at_ms.saturating_sub(before_ms)
}

#[cfg(test)]
mod tests;
