//! What the listening thread makes of an utterance: the
//! recognizer's text, judged by the [`EchoFilter`], becomes `voice.final`
//! and, while Jarvis speaks, `voice.bargein`.
//!
//! ```text
//! SpeechDetector ──► Hearing: Endpointer (recognizer) ──► voice.final
//!                             EchoFilter ──────────────► voice.bargein
//! ```
//!
//! The recognizer is fed from a speech start only, with the audio the
//! detector kept before it, and until the utterance ends: between
//! utterances it costs nothing. It is fed while a transcript is a request
//! (the conversation listens, or the push-to-talk key is held), while
//! Jarvis speaks, so a voice over his answer cuts it whatever the listening
//! state (EF-05, §6.1), and at rest while his name is listened for: the
//! name is looked for in the transcript, and [`Addressing`] tells a call
//! before `voice.wake` is sent ([ADR-0080]).
//!
//! [ADR-0080]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0080-wake-by-transcript.md
//!
//! While Jarvis is silent, a stop that opens the utterance ends the turn that
//! thinks, before the transcript ([`silent_turn`], ADR-0188).
//!
//! Barge-in comes from the text: as soon as the text of an utterance
//! heard over Jarvis's voice is not his own echo, Jarvis stops. Speech
//! alone is not enough: what AEC3 leaves of his voice (ADR-0036) still
//! reaches the speech detector. For the same reason the user's words often
//! come in an utterance that began on his echo: the words already judged
//! his are left out, and only the words heard after them are judged, cut
//! him, and make the request or the call. With the medium and heavy
//! recognition models, a second pass transcribes a request's audio again
//! once it has ended ([`whole`], ADR-0100).

use std::time::Instant;

use jarvis_protocol::{Lang, Timestamp, TurnId, VoiceEvent};

use super::config::{quiet_limit, vad_settings};
use crate::answer::JarvisVoice;
use crate::echo::{EchoFilter, EchoSettings, Heard, after_words, words};
use crate::speech::{SpeechDetector, SpeechEvent};
use crate::stt::{Block, EndpointSettings, Endpointer, ShortWord, SttEngine, SttError};
use crate::vad::{SAMPLE_RATE, Vad, samples_in};
use crate::wake::Addressing;
use one_speech::OneSpeech;
use over_voice::{AfterEcho, after_echo};
use silent_turn::SilentTurn;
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
    /// When it was read, for the echo filter.
    pub(super) now: Instant,
    /// Whether a transcript is a request now: the gate is open.
    pub(super) requests: bool,
    /// Whether Jarvis's name is listened for now (the listening mode, with
    /// `CoreSettings::wake_word` on): at rest, every utterance is
    /// transcribed and a call sends `voice.wake`.
    pub(super) names: bool,
}

/// The recognizer, the echo filter and Jarvis's voice, for the listening
/// thread.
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
    /// The language of what Jarvis said last: a partial text has none yet.
    said_lang: Lang,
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
    /// Words that open the utterance's text and were judged Jarvis's echo:
    /// the user's words come after them.
    echo_words: usize,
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
    /// Hears through `engine`, ending utterances with `settings`, telling
    /// Jarvis's echo with `filter`, transcribing in `lang`, the user's
    /// language setting.
    ///
    /// # Errors
    ///
    /// As [`Endpointer::new`].
    pub(super) fn new(
        engine: Box<dyn SttEngine>,
        settings: &EndpointSettings,
        filter: EchoFilter,
        lang: Lang,
    ) -> Result<Self, SttError> {
        let endpointer = Endpointer::new(engine, settings, lang)?;
        // The endpointer ends an utterance with text `end_silence`
        // (`unfinished_silence` in the middle of a sentence) and the
        // detector's start delay after its speech, and drops one without
        // text `silence_without_text` after it; the detector itself reports
        // the end `detector_silence` late. One more frame, and it is over.
        let longest = quiet_limit(settings);
        Ok(Self {
            endpointer,
            filter,
            sounding: None,
            over: None,
            silent: SilentTurn::default(),
            speech: OneSpeech::default(),
            said_lang: lang,
            feeding: false,
            quiet: 0,
            quiet_limit: samples_in(longest, SAMPLE_RATE).map_or(u64::MAX, |n| n as u64),
            judged_at: None,
            barged: false,
            cut: None,
            echo_words: 0,
            speech_start: None,
            short_words: None,
            released_at: 0,
            audio: Vec::new(),
            whole: Whole::new(),
            partial: None,
        })
    }

    /// The listening thread's hearing on `engine`, with its echo filter and
    /// its end of utterance, transcribing in `lang`.
    pub(super) fn on(engine: Box<dyn SttEngine>, lang: Lang) -> Result<Self, SttError> {
        let filter = EchoFilter::new(EchoSettings::default());
        let settings = EndpointSettings::with_detector(&vad_settings());
        Self::new(engine, &settings, filter, lang)
    }

    /// The user's language setting changed: the recognizer transcribes in
    /// it.
    pub(super) fn set_language(&mut self, lang: Lang) {
        self.endpointer.set_language(lang);
    }

    /// Jarvis is given `text` to say for `turn_id` (`VoiceLink::speak`).
    pub(super) fn said(&mut self, turn_id: &TurnId, text: &str, lang: Lang, now: Instant) {
        self.said_lang = lang;
        self.speech.said(turn_id);
        (self.filter).said(&self.speech.turn_of(turn_id), text, lang, now);
    }

    /// The voice of `turn_id` started sounding (`tts.started`).
    pub(super) fn sounds(&mut self, turn_id: TurnId, now: Instant) {
        // The turn may have ended on the core's side before its first
        // sentence sounded: its echo is possible again.
        (self.filter).said(&self.speech.turn_of(&turn_id), "", self.said_lang, now);
        self.sounding = Some(turn_id);
    }

    /// The voice of `turn_id` stopped (`tts.ended`).
    pub(super) fn silent(&mut self, turn_id: &TurnId, now: Instant) {
        if self.sounding.as_ref() == Some(turn_id) {
            self.sounding = None;
        }
        self.speech.silent(turn_id);
        let turn = self.speech.turn_of(turn_id);
        // The turn may end while its question still sounds.
        if self.sounding_turn().as_ref() != Some(&turn) {
            self.filter.stopped(&turn, now);
        }
    }

    /// The core ended `turn_id` (`VoiceLink::end_turn`): a turn whose voice
    /// never sounded has no `tts.ended`, so its echo stops being possible
    /// from here. One still sounding ends at its `tts.ended`, and one ended
    /// while another still sounds (a card's question, handed over behind the
    /// turn's words) at its own `tts.ended` or `tts.silent`: he speaks until
    /// then.
    pub(super) fn turn_ended(&mut self, turn_id: &TurnId, now: Instant) {
        self.silent.turn_ended(turn_id);
        self.speech.ended(turn_id);
        if self.sounding.is_none() {
            (self.filter).stopped(&self.speech.turn_of(turn_id), now);
        }
    }

    /// `turn_id` starts to run.
    pub(super) fn turn_started(&mut self, turn_id: TurnId) {
        self.silent.turn_started(turn_id);
    }

    /// Appends `voice.stop_heard` when the partial text just shown opens on a
    /// stop. That text is the user's words, without Jarvis's echo, heard
    /// with the gate open. While his voice sounds, the barge-in judges
    /// instead.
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
            self.echo_words = 0;
            self.over = None;
            self.silent.utterance_over();
            if let Some(SpeechEvent::Start { at }) = self.speech_start {
                self.silent.utterance_starts(at);
            }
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
        // Once an utterance ended, the next one is the next speech start's.
        for event in read.speech {
            if let SpeechEvent::Start { at } = event {
                self.silent.utterance_starts(*at);
            }
        }
        match self.endpointer.accept(&block) {
            Ok(Some(event)) => {
                self.judge_final(&event, read, out);
                self.whole.clear();
                self.judged_at = None;
                self.barged = false;
                self.echo_words = 0;
                self.over = self.sounding_turn();
                self.silent.utterance_over();
            }
            Ok(None) => {
                self.judge_partial(read.now, out);
                self.emit_partial(read.requests, read.now, out);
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
        now: Instant,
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
                    now,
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

    /// Short words said alone are recovered: « stop » while
    /// Jarvis's voice sounds, « oui », « non » and « stop » once it has
    /// finished, while a transcript is a request, and his name at rest.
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

    /// While Jarvis's voice sounds, a text that is not his echo cuts it,
    /// once per utterance. Once words of the utterance were judged his echo,
    /// the words after them decide alone ([`after_echo`]).
    fn judge_partial(&mut self, now: Instant, out: &mut Vec<VoiceEvent>) {
        if !self.may_cut() {
            return;
        }
        let at = self.endpointer.heard_at();
        if at.is_none() || at == self.judged_at {
            return;
        }
        self.judged_at = at;
        let text = self.endpointer.heard();
        // A partial text has no language yet: Jarvis's echo would be in his.
        let lang = self.said_lang;
        if self.echo_words == 0 {
            match self.filter.judge(&text, lang, now) {
                Heard::User => self.barge_in(out),
                Heard::Echo => self.echo_words = words(&text, lang).len(),
                Heard::Nothing => {}
            }
            return;
        }
        match after_echo(&self.filter, self.echo_words, &text, lang, now) {
            AfterEcho::Echo(count) => self.echo_words = count,
            AfterEcho::Unsure => {}
            AfterEcho::User => self.barge_in(out),
        }
    }

    /// The utterance ended: the user's words cut Jarvis if he still speaks,
    /// and are a request if the gate is open; at rest, a call by his name
    /// sends `voice.wake` (EF-25). His echo is dropped either way: Jarvis
    /// saying his own name never wakes him.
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
        // An utterance that began on Jarvis's echo is the user's when his
        // words after the echo cut Jarvis, or would have.
        let heard = if self.echo_words == 0 {
            self.filter.judge(text, *lang, read.now)
        } else if self.barged
            || after_echo(&self.filter, self.echo_words, text, *lang, read.now) == AfterEcho::User
        {
            Heard::User
        } else {
            Heard::Echo
        };
        match heard {
            // Never the transcript: it is what was said (ENF-10).
            Heard::Echo => tracing::debug!("Jarvis's own voice heard, dropped"),
            Heard::Nothing => tracing::debug!("transcript without words dropped"),
            Heard::User => {
                if self.may_cut() {
                    self.barge_in(out);
                }
                // The user's words, without the echo of Jarvis's voice that
                // opened the utterance or came between them.
                let kept = (self.filter).without_echo(
                    after_words(text, self.echo_words, *lang),
                    *lang,
                    read.now,
                );
                let said = kept.as_str();
                // His words taken out, that opened the utterance or not: a
                // second pass on the whole audio would write them back.
                let echo = (words(text, *lang).len()).saturating_sub(words(said, *lang).len());
                let start = speech_start_ms.filter(|_| !opens_on_echo(text, said, *lang));
                if read.requests {
                    // Called again during a conversation: the window opens
                    // again, and all the user's words are the request.
                    if read.names && matches!(Addressing::read(said), Addressing::Call { .. }) {
                        out.push(VoiceEvent::Wake);
                    }
                    let again = (self.whole).again(&mut self.endpointer, said, *lang, echo);
                    out.push(VoiceEvent::Final {
                        text: again.unwrap_or_else(|| said.to_owned()),
                        lang: *lang,
                        speech_start_ms: start,
                        speech_end_ms: *speech_end_ms,
                    });
                } else if read.names {
                    self.addressed(said, echo, *lang, start, *speech_end_ms, out);
                }
            }
        }
        self.clear_partial_after(out, before);
    }

    /// A text heard at rest: a call sends `voice.wake`, then its request
    /// when it says one (« Jarvis, quelle heure est-il ? »); any other
    /// text opens nothing. `echo` words of Jarvis's were taken
    /// out of `text`.
    fn addressed(
        &mut self,
        text: &str,
        echo: usize,
        lang: Lang,
        start: Option<Timestamp>,
        end: Timestamp,
        out: &mut Vec<VoiceEvent>,
    ) {
        match Addressing::read(text) {
            Addressing::Call { request } => {
                if self.may_cut() {
                    self.barge_in(out);
                }
                out.push(VoiceEvent::Wake);
                if !request.is_empty() {
                    out.push(VoiceEvent::Final {
                        text: (self.whole).request(&mut self.endpointer, text, lang, echo, request),
                        lang,
                        speech_start_ms: start,
                        speech_end_ms: end,
                    });
                }
            }
            // Never the transcript: it is what was said (ENF-10).
            Addressing::NotACall => tracing::debug!("no call heard"),
        }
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

/// Whether `text`, an utterance's, opens on Jarvis's echo, `said` being the
/// user's words in it: the speech then began before theirs.
fn opens_on_echo(text: &str, said: &str, lang: Lang) -> bool {
    words(text, lang).first() != words(said, lang).first()
}

mod cut;
mod one_speech;
mod over_voice;
mod partial;
mod replay;
mod silent_turn;
#[cfg(test)]
mod tests;
mod whole;
pub use whole::opens_on_stop;
