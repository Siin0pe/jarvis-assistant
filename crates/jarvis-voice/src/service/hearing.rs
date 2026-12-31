//! What the listening thread makes of an utterance: the recognizer's text
//! becomes `voice.final` and, while Jarvis speaks, `voice.bargein`.
//!
//! ```text
//! SpeechDetector ──► Hearing: Endpointer (recognizer) ──► voice.final
//!                             « stop » ─────────────────► voice.bargein
//! ```
//!
//! The recognizer is fed from a speech start only, with the audio the
//! detector kept before it, and until the utterance ends: between
//! utterances it costs nothing. It is fed while a transcript is a request
//! (the conversation listens, or the push-to-talk key is held), while
//! Jarvis speaks, so a voice over his answer cuts it whatever the listening
//! state (EF-05, §6.1), and at rest while his name is listened for: the
//! name is looked for in the transcript ([`names_jarvis`]) before
//! `voice.wake` is sent ([ADR-0080]).
//!
//! [ADR-0080]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0080-wake-by-transcript.md
//!
//! While Jarvis is silent, a stop that opens the utterance ends the turn that
//! thinks, before the transcript ([`silent_turn`], ADR-0188).
//!
//! Barge-in comes from the text: as soon as an utterance heard over
//! Jarvis's voice opens on « stop », Jarvis stops. Speech alone is not
//! enough: what AEC3 leaves of his voice (ADR-0036) still reaches the
//! speech detector. Every other text heard over him arrives whole: the
//! words of a transcript are never compared with his own; a lone « oui »
//! or « non » while he speaks is still taken for his echo. With the medium
//! and heavy recognition models, a second pass transcribes a request's
//! audio again once it has ended ([`whole`], ADR-0100).

use jarvis_protocol::{Lang, Timestamp, TurnId, VoiceEvent};

use super::config::{quiet_limit, vad_settings};
use crate::answer::JarvisVoice;
use crate::echo::{EchoFilter, Heard};
use crate::speech::{SpeechDetector, SpeechEvent};
use crate::stt::{Block, EndpointSettings, Endpointer, ShortWord, SttEngine, SttError};
use crate::vad::{SAMPLE_RATE, Vad, samples_in};
use crate::wake::names_jarvis;
use one_speech::OneSpeech;
use silent_turn::{SilentTurn, stops_already};
use whole::Whole;

/// One block the listening thread read.
#[derive(Debug, Clone, Copy)]
pub(super) struct Read<'a> {
    /// The microphone, echo removed, as the detector received it.
    pub(super) samples: &'a [f32],
    /// The speech starts and ends the detector found in it.
    pub(super) speech: &'a [SpeechEvent],
    /// When it was read, in milliseconds since the Unix epoch.
    pub(super) at_ms: u64,
    /// Whether a transcript is a request now: the gate is open.
    pub(super) requests: bool,
    /// Whether Jarvis's name is listened for now (the listening mode, with
    /// `CoreSettings::wake_word` on): at rest, every utterance is
    /// transcribed and the name sends `voice.wake`.
    pub(super) names: bool,
}

/// The recognizer, the lone-answer rule and Jarvis's voice, for the
/// listening thread.
pub(super) struct Hearing {
    endpointer: Endpointer<Box<dyn SttEngine>>,
    filter: EchoFilter,
    /// The turn whose voice sounds: from its `tts.started` to its
    /// `tts.ended`.
    sounding: Option<TurnId>,
    /// The turn the utterance under way is heard over: the one sounding when
    /// it began, or the first to sound during it. Only that turn is cut by
    /// it: once a « stop » cuts it, the next answer may start while the
    /// stop's text is still to come, and the stop is not for that answer.
    over: Option<TurnId>,
    /// The turn that runs, for a stop said while Jarvis is silent.
    silent: SilentTurn,
    /// The turn's words and its questions, one speech for `over` and `filter`.
    speech: OneSpeech,
    /// The recognizer is fed: an utterance is under way.
    feeding: bool,
    /// Samples read since the detector last heard speech while feeding.
    quiet: u64,
    /// Past this many quiet samples the endpointer has ended or dropped
    /// the utterance, but for a short take still transcribed: feeding
    /// stops.
    quiet_limit: u64,
    /// Where the text was last judged for a barge-in.
    judged_at: Option<u64>,
    /// A barge-in was sent for this utterance.
    barged: bool,
    /// Takes each barge-in as soon as it is judged ([`cut`]); `None` when
    /// the caller reads it with the block's events.
    cut: Option<Box<dyn FnMut()>>,
    /// The start of the speech the detector hears, `None` in a silence.
    speech_start: Option<SpeechEvent>,
    /// What the endpointer was last told for the short words:
    /// none at first, as the endpointer starts.
    short_words: Option<ShortWord>,
    /// Where the last released key ended the audio: a later utterance never
    /// reads the words before it again.
    released_at: u64,
    /// The audio read back from the history at a speech start.
    audio: Vec<f32>,
    /// The utterance's audio, for the second pass.
    whole: Whole,
    /// The partial text shown to the user, to emit only changes; never
    /// logged.
    partial: Option<String>,
}

impl std::fmt::Debug for Hearing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hearing")
            .field("sounding", &self.sounding)
            .field("feeding", &self.feeding)
            .field("barged", &self.barged)
            .finish_non_exhaustive()
    }
}

impl Hearing {
    /// Hears through `engine`, ending utterances with `settings`,
    /// transcribing in `lang`, the user's language setting.
    ///
    /// # Errors
    ///
    /// As [`Endpointer::new`].
    pub(super) fn new(
        engine: Box<dyn SttEngine>,
        settings: &EndpointSettings,
        lang: Lang,
    ) -> Result<Self, SttError> {
        let endpointer = Endpointer::new(engine, settings, lang)?;
        // The endpointer ends an utterance with text `end_silence` and the
        // detector's start delay after its speech, and drops one without
        // text `silence_without_text` after it; the detector itself reports
        // the end `detector_silence` late. One more frame, and it is over.
        let longest = quiet_limit(settings);
        Ok(Self {
            endpointer,
            filter: EchoFilter::new(),
            sounding: None,
            over: None,
            silent: SilentTurn::default(),
            speech: OneSpeech::default(),
            feeding: false,
            quiet: 0,
            quiet_limit: samples_in(longest, SAMPLE_RATE).map_or(u64::MAX, |n| n as u64),
            judged_at: None,
            barged: false,
            cut: None,
            speech_start: None,
            short_words: None,
            released_at: 0,
            audio: Vec::new(),
            whole: Whole::new(),
            partial: None,
        })
    }

    /// The listening thread's hearing on `engine`, with its end of
    /// utterance, transcribing in `lang`.
    pub(super) fn on(engine: Box<dyn SttEngine>, lang: Lang) -> Result<Self, SttError> {
        let settings = EndpointSettings::with_detector(&vad_settings());
        Self::new(engine, &settings, lang)
    }

    /// The user's language setting changed: the recognizer transcribes in
    /// it.
    pub(super) fn set_language(&mut self, lang: Lang) {
        self.endpointer.set_language(lang);
    }

    /// Jarvis is given a sentence to say for `turn_id` (`VoiceLink::speak`).
    pub(super) fn said(&mut self, turn_id: &TurnId) {
        self.speech.said(turn_id);
        self.filter.said(&self.speech.turn_of(turn_id));
    }

    /// The voice of `turn_id` started sounding (`tts.started`).
    pub(super) fn sounds(&mut self, turn_id: TurnId) {
        // The turn may have ended on the core's side before its first
        // sentence sounded: a lone answer is his echo again.
        self.filter.said(&self.speech.turn_of(&turn_id));
        self.sounding = Some(turn_id);
    }

    /// The voice of `turn_id` stopped (`tts.ended`).
    pub(super) fn silent(&mut self, turn_id: &TurnId) {
        if self.sounding.as_ref() == Some(turn_id) {
            self.sounding = None;
        }
        self.speech.silent(turn_id);
        let turn = self.speech.turn_of(turn_id);
        // The turn may end while its question still sounds.
        if self.sounding_turn().as_ref() != Some(&turn) {
            self.filter.stopped(&turn);
        }
    }

    /// The core ended `turn_id` (`VoiceLink::end_turn`): a turn whose voice
    /// never sounded has no `tts.ended`, so a lone answer is the user's from
    /// here. One still sounding ends at its `tts.ended`, and one ended while
    /// another still sounds (a card's question, handed over behind the
    /// turn's words) at its own `tts.ended` or `tts.silent`: he speaks until
    /// then.
    pub(super) fn turn_ended(&mut self, turn_id: &TurnId) {
        self.silent.turn_ended(turn_id);
        self.speech.ended(turn_id);
        if self.sounding.is_none() {
            self.filter.stopped(&self.speech.turn_of(turn_id));
        }
    }

    /// `turn_id` starts to run.
    pub(super) fn turn_started(&mut self, turn_id: TurnId) {
        self.silent.turn_started(turn_id);
    }

    /// Appends `voice.stop_heard` when the partial text just shown opens on a
    /// stop. That text is the user's words heard with the gate open. While
    /// his voice sounds, the barge-in judges instead.
    fn judge_silent_stop(&mut self, end: u64, read_at_ms: u64, out: &mut Vec<VoiceEvent>) {
        if self.sounding.is_some() || self.barged {
            return;
        }
        if let Some(partial) = self.partial.as_deref() {
            out.extend(self.silent.stop_heard(partial, end, read_at_ms));
        }
    }

    /// Reads one block: appends `voice.bargein` and `voice.final` to `out`.
    pub(super) fn hear<V: Vad>(
        &mut self,
        read: &Read<'_>,
        detector: &SpeechDetector<V>,
        out: &mut Vec<VoiceEvent>,
    ) {
        // Every speech start, heard or not: the gate may open, or Jarvis's
        // voice start, in the middle of it.
        for event in read.speech {
            self.speech_start = match event {
                SpeechEvent::Start { .. } => Some(*event),
                SpeechEvent::End { .. } => None,
            };
        }
        if !read.requests && self.sounding.is_none() && !read.names {
            // Neither a request nor a barge-in can come of it.
            self.drop_utterance(out);
            return;
        }
        self.short_words(read);
        let history = detector.history();
        let end = history.received();
        let replay;
        let block = if self.feeding {
            self.whole.push(read.samples);
            Block {
                samples: read.samples,
                speech: read.speech,
                end,
                read_at_ms: read.at_ms,
            }
        } else {
            // Fed from a speech start, with the audio kept before it.
            let Some((from, events)) = self.replay(read.speech, detector.is_speaking()) else {
                // No speech under way: nothing to read.
                self.drop_utterance(out);
                return;
            };
            replay = events;
            self.audio.clear();
            let from = from.max(history.oldest()).max(self.released_at);
            if let Err(error) = history.read(from..end, &mut self.audio) {
                tracing::warn!(%error, "utterance no longer in the history");
                self.drop_utterance(out);
                return;
            }
            self.endpointer.reset();
            self.whole.clear();
            self.whole.push(&self.audio);
            self.feeding = true;
            self.quiet = 0;
            self.judged_at = None;
            self.barged = false;
            self.over = None;
            Block {
                samples: &self.audio,
                speech: &replay,
                end,
                read_at_ms: read.at_ms,
            }
        };
        if self.over.is_none() {
            self.over = self.sounding_turn();
        }
        match self.endpointer.accept(&block) {
            Ok(Some(event)) => {
                self.judge_final(&event, read, out);
                self.whole.clear();
                self.judged_at = None;
                self.barged = false;
                self.over = self.sounding_turn();
            }
            Ok(None) => {
                self.silent.follow(self.endpointer.speech_start());
                self.judge_partial(out);
                self.emit_partial(read.requests, out);
                self.judge_silent_stop(end, read.at_ms, out);
            }
            Err(error) => {
                tracing::warn!(%error, "speech recognition failed");
                self.clear_partial(out);
            }
        }
        if detector.is_speaking() {
            self.quiet = 0;
        } else {
            // Counted from the speech's end when this block holds it: the
            // utterance replayed with it is not silence.
            self.quiet = match read.speech.last() {
                Some(SpeechEvent::End { at }) => end.saturating_sub(*at),
                _ => self.quiet + read.samples.len() as u64,
            };
            // A short take decodes a chunk per block: it may end
            // long after the silence that would end any utterance.
            if self.quiet > self.quiet_limit && !self.endpointer.recovering() {
                self.drop_utterance(out);
            }
        }
    }

    /// The audio stops where the detector's history ends, read at
    /// `read_at_ms` (the push-to-talk key was released): the utterance
    /// under way ends there.
    pub(super) fn finish<V: Vad>(
        &mut self,
        detector: &SpeechDetector<V>,
        read_at_ms: u64,
        out: &mut Vec<VoiceEvent>,
    ) {
        if !std::mem::take(&mut self.feeding) {
            return;
        }
        self.released_at = detector.history().received();
        match self.endpointer.finish(self.released_at, read_at_ms) {
            Ok(Some(event)) => {
                let read = Read {
                    samples: &[],
                    speech: &[],
                    at_ms: read_at_ms,
                    requests: true,
                    names: false,
                };
                self.judge_final(&event, &read, out);
            }
            Ok(None) => {
                tracing::debug!("utterance without text dropped");
                self.clear_partial(out);
            }
            Err(error) => {
                tracing::warn!(%error, "speech recognition failed");
                self.clear_partial(out);
            }
        }
    }

    /// Stops feeding the recognizer and forgets the utterance under way:
    /// the audio stopped, or nothing can come of it.
    pub(super) fn drop_utterance(&mut self, out: &mut Vec<VoiceEvent>) {
        self.clear_partial(out);
        if std::mem::take(&mut self.feeding) {
            self.endpointer.reset();
        }
    }

    /// Short words said alone are recovered: while Jarvis's voice sounds,
    /// while a transcript is a request, and his name at rest.
    fn short_words(&mut self, read: &Read<'_>) {
        let word = if self.sounding.is_some() {
            Some(ShortWord::Answer(JarvisVoice::Speaking))
        } else if read.requests {
            Some(ShortWord::Answer(JarvisVoice::Finished))
        } else {
            read.names.then_some(ShortWord::Name)
        };
        if self.short_words != word {
            self.short_words = word;
            self.endpointer.recover_short_words(word);
        }
    }

    /// While Jarvis's voice sounds, a text that opens on « stop » cuts it,
    /// once per utterance.
    fn judge_partial(&mut self, out: &mut Vec<VoiceEvent>) {
        if !self.may_cut() {
            return;
        }
        let at = self.endpointer.heard_at();
        if at.is_none() || at == self.judged_at {
            return;
        }
        self.judged_at = at;
        let text = self.endpointer.heard();
        if stops_already(&text) {
            self.barge_in(out);
        }
    }

    /// The utterance ended: the user's words cut Jarvis if he still speaks,
    /// and are a request if the gate is open; at rest, his name sends
    /// `voice.wake` (EF-25). A lone « oui » or « non » while he speaks is
    /// his echo and dropped; every other text goes whole, as heard.
    fn judge_final(&mut self, event: &VoiceEvent, read: &Read<'_>, out: &mut Vec<VoiceEvent>) {
        let before = out.len();
        let VoiceEvent::Final {
            text,
            lang,
            speech_start_ms,
            speech_end_ms,
        } = event
        else {
            self.clear_partial_after(out, before);
            return;
        };
        let heard = self.filter.judge(text);
        match heard {
            Heard::Echo => tracing::debug!("a lone answer while Jarvis speaks, dropped"),
            Heard::Nothing => tracing::debug!("transcript without words dropped"),
            Heard::User => {
                let said = text.as_str();
                if self.may_cut() && stops_already(said) {
                    self.barge_in(out);
                }
                if read.requests {
                    // Named again during a conversation: the window opens
                    // again, and all the user's words are the request.
                    if read.names && names_jarvis(said) {
                        out.push(VoiceEvent::Wake);
                    }
                    out.push(VoiceEvent::Final {
                        text: (self.whole).request(&mut self.endpointer, said, *lang),
                        lang: *lang,
                        speech_start_ms: *speech_start_ms,
                        speech_end_ms: *speech_end_ms,
                    });
                } else if read.names {
                    self.addressed(said, *lang, *speech_start_ms, *speech_end_ms, out);
                }
            }
        }
        self.clear_partial_after(out, before);
    }

    /// A text heard at rest: one that says the name sends `voice.wake`,
    /// then the whole text as the request; any other opens nothing.
    fn addressed(
        &mut self,
        text: &str,
        lang: Lang,
        start: Option<Timestamp>,
        end: Timestamp,
        out: &mut Vec<VoiceEvent>,
    ) {
        // Never the transcript: it is what was said (ENF-10).
        if !names_jarvis(text) {
            tracing::debug!("name not heard");
            return;
        }
        if self.may_cut() && stops_already(text) {
            self.barge_in(out);
        }
        out.push(VoiceEvent::Wake);
        out.push(VoiceEvent::Final {
            text: (self.whole).request(&mut self.endpointer, text, lang),
            lang,
            speech_start_ms: start,
            speech_end_ms: end,
        });
    }

    /// Whether the utterance under way may still cut Jarvis: the turn it is
    /// heard over sounds, and it has not cut it already.
    fn may_cut(&self) -> bool {
        !self.barged && self.sounding.is_some() && self.sounding_turn() == self.over
    }

    /// The turn whose speech sounds, the one that asks for a question.
    fn sounding_turn(&self) -> Option<TurnId> {
        self.sounding.as_ref().map(|id| self.speech.turn_of(id))
    }
}

mod cut;
mod one_speech;
mod partial;
mod replay;
mod silent_turn;
#[cfg(test)]
mod tests;
mod whole;
pub use whole::opens_on_stop;
