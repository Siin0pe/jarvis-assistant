//! The endpointer's state: the utterance under way and the limits that end
//! it, in samples, apart from its rules.

use crate::speech::SpeechEvent;
use crate::stt::ports::Transcript;

/// [`EndpointSettings`](super::EndpointSettings) in samples at
/// [`SAMPLE_RATE`](crate::vad::SAMPLE_RATE).
#[derive(Debug, Clone, Copy)]
pub(super) struct Limits {
    /// `end_silence`, then `detector_start` for a start not yet reported.
    pub(super) end_wait: u64,
    /// `unfinished_silence`, then `detector_start`, as `end_wait`.
    pub(super) unfinished_wait: u64,
    pub(super) silence_without_text: u64,
    pub(super) max_utterance: u64,
    pub(super) detector_silence: u64,
    pub(super) detector_start: u64,
}

/// The utterance under way.
#[derive(Debug, Clone, Default)]
pub(super) struct Utterance {
    /// Where its first speech starts, once the detector heard one.
    pub(super) start: Option<u64>,
    /// Where the audio fed for it started: after the previous utterance.
    pub(super) opened: u64,
    /// Whether the detector hears speech.
    pub(super) speaking: bool,
    /// Where the last speech ended, the detector's own silence taken off.
    pub(super) speech_end: Option<u64>,
    /// Where the text last changed.
    pub(super) text_at: Option<u64>,
    /// Final texts the recognizer gave, in order. Its own endpoint rules
    /// (sherpa-onnx's, with the same silences) may end a segment in a pause
    /// the speech detector does not count as an end, so a final transcript
    /// is a segment here, joined to the next one.
    pub(super) finals: Vec<String>,
    /// The partial text after them.
    pub(super) partial: String,
    /// Whether its speech was already transcribed again on its own.
    pub(super) short_tried: bool,
    /// Where speech heard after that started, the latest: it is tried on
    /// its own in turn when the first take gave nothing (« non »… « non »).
    pub(super) resumed: Option<u64>,
}

impl Utterance {
    pub(super) fn opened_at(position: u64, speaking: bool) -> Self {
        Self {
            start: speaking.then_some(position),
            opened: position,
            speaking,
            ..Self::default()
        }
    }

    /// Its final pieces, then the partial text that follows them.
    pub(super) fn text(&self) -> String {
        let mut text = self.finals.join(" ");
        if !self.partial.is_empty() {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&self.partial);
        }
        text
    }

    /// Its last piece: what the text ends with.
    pub(super) fn last_text(&self) -> &str {
        if self.partial.is_empty() {
            self.finals.last().map_or("", String::as_str)
        } else {
            &self.partial
        }
    }

    pub(super) fn has_text(&self) -> bool {
        !self.finals.is_empty() || !self.partial.is_empty()
    }

    pub(super) fn take(&mut self, transcript: Transcript, at: u64) {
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

    /// Once no short take is under way: speech that resumed after the
    /// first one is tried on its own in turn, unless the stream heard a
    /// request.
    pub(super) fn retry_resumed(&mut self) {
        if self.has_text() {
            return;
        }
        if let Some(start) = self.resumed.take() {
            self.start = Some(start);
            self.short_tried = false;
            if self.speaking {
                self.speech_end = None;
            }
        }
    }

    pub(super) fn hear(&mut self, event: SpeechEvent, limits: &Limits) {
        match event {
            // `from` reaches `pre_speech` back for the audio; the speech
            // itself began about `min_speech` before it was noticed.
            SpeechEvent::Start { detected_at, .. } => {
                self.speaking = true;
                let start = detected_at
                    .saturating_sub(limits.detector_start)
                    .max(self.opened);
                self.start.get_or_insert(start);
                if self.short_tried {
                    self.resumed = Some(start);
                }
            }
            SpeechEvent::End { at } => {
                self.speaking = false;
                let start = self.start.unwrap_or(self.opened);
                self.speech_end = Some(at.saturating_sub(limits.detector_silence).max(start));
            }
        }
    }
}
