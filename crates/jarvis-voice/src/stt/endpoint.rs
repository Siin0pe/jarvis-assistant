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
//! [ADR-0034]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0034-voice-models.md

use std::time::Duration;

use jarvis_protocol::{Lang, VoiceEvent};
use tracing::debug;

use super::model::TransducerSettings;
use super::ports::{SttEngine, SttError, Transcript};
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
    /// ([`TransducerSettings::NEMOTRON`]). The detector reports an end after
    /// 500 ms of silence and a start after 250 ms of speech ([ADR-0033]),
    /// so `voice.final` comes 1.05 s after the end of speech, which it
    /// carries.
    ///
    /// [ADR-0033]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0033-silero-vad-v6.md
    /// [ADR-0034]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0034-voice-models.md
    pub const BENCH: Self = Self {
        end_silence: TransducerSettings::NEMOTRON.end_silence,
        silence_without_text: TransducerSettings::NEMOTRON.silence_without_text,
        max_utterance: TransducerSettings::NEMOTRON.max_utterance,
        detector_silence: Duration::from_millis(500),
        detector_start: Duration::from_millis(250),
    };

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
            end_silence: samples(self.end_silence)?,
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
    end_silence: u64,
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
    /// Final texts the recognizer gave, in order: it may end a segment of
    /// its own in a pause.
    finals: Vec<String>,
    /// The partial text after them.
    partial: String,
    /// The last language the recognizer gave.
    lang: Option<Lang>,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// Silence after its text: the speech ended at this position.
    Silence(u64),
    /// Too long: cut at this position.
    Cut(u64),
    /// Silence and no text: dropped.
    Nothing,
}

/// Decides the end of each utterance and gives its `voice.final`.
///
/// Feed it every block of audio the listening thread reads while it
/// listens ([`Endpointer::accept`]); at rest, feed it nothing (ENF-02).
pub struct Endpointer<E> {
    engine: E,
    limits: Limits,
    /// The language of a text whose language cannot be told: the user's.
    fallback: Lang,
    detector: whatlang::Detector,
    utterance: Utterance,
    /// Position after the last block.
    position: u64,
    /// Whether the next block opens a new stream: at the start and after a
    /// [`reset`](Endpointer::reset).
    fresh: bool,
}

impl<E> std::fmt::Debug for Endpointer<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Endpointer")
            .field("limits", &self.limits)
            .field("fallback", &self.fallback)
            .field("position", &self.position)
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
            fallback,
            detector: whatlang::Detector::with_allowlist(vec![
                whatlang::Lang::Fra,
                whatlang::Lang::Eng,
            ]),
            utterance: Utterance::default(),
            position: 0,
            fresh: true,
        })
    }

    /// Drops the utterance under way and the recognizer's audio: call it
    /// before feeding again after a silence it was not fed (the wake word,
    /// a new turn of a conversation), so an earlier sentence cannot leak
    /// into the new one. The next block opens a new utterance.
    pub fn reset(&mut self) {
        self.engine.reset();
        self.utterance = Utterance::default();
        self.fresh = true;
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
        self.position = block.end;
        let transcripts = match self.engine.accept(block.samples) {
            Ok(transcripts) => transcripts,
            Err(error) => {
                self.engine.reset();
                self.reopen();
                return Err(error);
            }
        };
        for transcript in transcripts {
            self.utterance.take(transcript, block.end);
        }
        for &event in block.speech {
            self.utterance.hear(event, &self.limits);
        }
        match self.ending() {
            None => Ok(None),
            // The recognizer keeps its audio: it gave no text that could
            // leak, and a reset would drop the audio it has not decoded
            // yet, which may hold the start of a request the detector has
            // not noticed (up to a 1.12 s chunk). Its own rule ends its
            // silences.
            Some(Ending::Nothing) => {
                debug!("utterance without text dropped");
                self.reopen();
                Ok(None)
            }
            Some(Ending::Silence(end)) => self.close(end, block),
            Some(Ending::Cut(end)) => {
                debug!("utterance cut at its longest length");
                self.close(end, block)
            }
        }
    }

    /// Whether the utterance under way ends at the current position.
    fn ending(&self) -> Option<Ending> {
        let u = &self.utterance;
        let now = self.position;
        if let Some(start) = u.start
            && now.saturating_sub(start) >= self.limits.max_utterance
            && u.has_text()
        {
            let end = if u.speaking {
                now
            } else {
                u.speech_end.unwrap_or(now)
            };
            return Some(Ending::Cut(end));
        }
        if u.speaking {
            return None;
        }
        if u.has_text() {
            // Without a speech end from the detector, the text's last change.
            let end = u.speech_end.or(u.text_at)?;
            (now.saturating_sub(end) >= self.limits.end_silence + self.limits.detector_start)
                .then_some(Ending::Silence(end))
        } else {
            let since = u.speech_end.unwrap_or(u.opened);
            (now.saturating_sub(since) >= self.limits.silence_without_text)
                .then_some(Ending::Nothing)
        }
    }

    /// Flushes the recognizer and gives the utterance's `voice.final`.
    fn close(&mut self, end: u64, block: &Block<'_>) -> Result<Option<VoiceEvent>, SttError> {
        let flushed = self.engine.finish();
        let next = Utterance::opened_at(self.position, self.utterance.speaking);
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
            utterance.take(transcript, self.position);
        }
        let mut text = utterance.finals.join(" ");
        if !utterance.partial.is_empty() {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&utterance.partial);
        }
        if text.is_empty() {
            return Ok(None);
        }
        let lang = utterance.lang.unwrap_or_else(|| self.language_of(&text));
        // Samples are 1/16 ms: count back from the block's last sample.
        let before_ms = block.end.saturating_sub(end) * 1_000 / u64::from(SAMPLE_RATE);
        Ok(Some(VoiceEvent::Final {
            text,
            lang,
            speech_end_ms: block.read_at_ms.saturating_sub(before_ms),
        }))
    }

    /// French or English, as the text reads; the user's language when the
    /// text does not tell it reliably. With two languages allowed, whatlang
    /// 0.18 always picks one: « non », « merci » or « d'accord » come out
    /// English, unreliable (found in review), so only a reliable answer
    /// counts.
    fn language_of(&self, text: &str) -> Lang {
        match self.detector.detect(text) {
            Some(info) if info.is_reliable() => match info.lang() {
                whatlang::Lang::Eng => Lang::En,
                whatlang::Lang::Fra => Lang::Fr,
                _ => self.fallback,
            },
            _ => self.fallback,
        }
    }

    /// Opens the next utterance where the current one stands.
    fn reopen(&mut self) {
        self.utterance = Utterance::opened_at(self.position, self.utterance.speaking);
    }
}

#[cfg(test)]
mod tests;
