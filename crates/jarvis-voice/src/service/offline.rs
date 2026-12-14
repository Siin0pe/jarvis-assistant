//! The listening chain fed with audio its caller reads, not a microphone:
//! the speech detector and the [`Hearing`] of the listening thread, with
//! the thread's settings, so a bench replays recordings into the chain
//! Jarvis runs (wake by the name, requests, second pass) and reads the
//! events it would send.
//!
//! ```text
//! recording ──► OfflineListening: SpeechDetector ──► Hearing ──► voice.speech_start, voice.wake, voice.final
//! ```
//!
//! No echo canceller and no voice: nothing is said, so nothing is echo.

use std::time::Instant;

use jarvis_protocol::{Lang, VoiceEvent};

use super::config::detector_settings;
use super::hearing::{Hearing, Read};
use super::listening::hearing_on;
use super::ports::VoiceStartError;
use crate::speech::{SpeechDetector, SpeechEvent};
use crate::stt::SttEngine;
use crate::vad::Vad;

/// What the core's listening state makes of an utterance, as the
/// listening thread's gate says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Listen {
    /// At rest, the name listened for: only a call opens a turn, with
    /// `voice.wake`.
    Names,
    /// A conversation listens (the follow-up window after an answer): every
    /// utterance is a request, and a call opens the window again.
    Requests,
}

/// The listening thread's speech detector and hearing, read one block at a
/// time by its caller.
pub struct OfflineListening {
    detector: SpeechDetector<Box<dyn Vad>>,
    hearing: Hearing,
    found: Vec<SpeechEvent>,
}

impl std::fmt::Debug for OfflineListening {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OfflineListening")
            .field("hearing", &self.hearing)
            .finish_non_exhaustive()
    }
}

impl OfflineListening {
    /// The chain on `vad` and `engine`, as [`ListeningParts`](crate::ListeningParts)
    /// gives them, transcribing in `lang`.
    ///
    /// # Errors
    ///
    /// [`VoiceStartError::Thread`] when the detector or the hearing
    /// refuses the listening thread's settings.
    pub fn new(
        vad: Box<dyn Vad>,
        engine: Box<dyn SttEngine>,
        lang: Lang,
    ) -> Result<Self, VoiceStartError> {
        let detector = SpeechDetector::new(vad, &detector_settings())
            .map_err(|error| VoiceStartError::Thread(error.to_string()))?;
        let hearing =
            hearing_on(engine, lang).map_err(|error| VoiceStartError::Thread(error.to_string()))?;
        Ok(Self {
            detector,
            hearing,
            found: Vec::new(),
        })
    }

    /// Reads one block of 16 kHz samples, as the thread reads one frame
    /// ([`FRAME_SAMPLES`](crate::FRAME_SAMPLES)) of the microphone, at
    /// `at_ms` since the Unix epoch and `now`: appends the events the
    /// thread would send to `out`. `voice.speech_start` is sent while
    /// requests are heard, as the thread sends it.
    pub fn read(
        &mut self,
        samples: &[f32],
        at_ms: u64,
        now: Instant,
        listen: Listen,
        out: &mut Vec<VoiceEvent>,
    ) {
        self.found.clear();
        self.detector.push(samples, &mut self.found);
        let requests = listen == Listen::Requests;
        if requests
            && self
                .found
                .iter()
                .any(|event| event.voice_event() == Some(VoiceEvent::SpeechStart))
        {
            out.push(VoiceEvent::SpeechStart);
        }
        let read = Read {
            samples,
            speech: &self.found,
            at_ms,
            now,
            requests,
            names: true,
        };
        self.hearing.hear(&read, &self.detector, out);
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use jarvis_protocol::{Lang, VoiceEvent};

    use super::{Listen, OfflineListening};
    use crate::stt::{ScriptedStt, ScriptedUtterance};
    use crate::vad::{FRAME_SAMPLES, Frame, Vad};

    /// Speech is any frame louder than 0.05 on average.
    struct Loud;

    impl Vad for Loud {
        fn detect(&mut self, frame: &Frame) -> bool {
            frame.iter().map(|s| s.abs()).sum::<f32>() / 512.0 > 0.05
        }

        fn reset(&mut self) {}
    }

    /// The events of `text` said once, 1 s loud then 3 s of silence, read
    /// a frame at a time.
    fn events(text: &str, listen: Listen) -> Vec<VoiceEvent> {
        let stt = ScriptedStt::new(
            vec![ScriptedUtterance {
                text: text.to_owned(),
                lang: Some(Lang::Fr),
                silence_before: Duration::from_millis(100),
            }],
            Duration::from_millis(200),
            Duration::from_millis(600),
        );
        let mut listening = OfflineListening::new(Box::new(Loud), Box::new(stt), Lang::Fr)
            .expect("the thread's settings");
        let loud = vec![0.3_f32; FRAME_SAMPLES];
        let quiet = vec![0.0_f32; FRAME_SAMPLES];
        let start = Instant::now();
        let mut out = Vec::new();
        for frame in 0..125_u64 {
            let samples = if frame < 31 { &loud } else { &quiet };
            let elapsed = Duration::from_millis(frame * 32);
            listening.read(
                samples,
                1_000 + frame * 32,
                start + elapsed,
                listen,
                &mut out,
            );
        }
        out
    }

    fn finals(events: &[VoiceEvent]) -> Vec<String> {
        events
            .iter()
            .filter_map(|event| match event {
                VoiceEvent::Final { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_call_at_rest_wakes_jarvis_and_gives_its_request() {
        let events = events("Jarvis, quelle heure est-il ?", Listen::Names);
        assert_eq!(events.first(), Some(&VoiceEvent::Wake));
        assert_eq!(finals(&events), ["quelle heure est-il ?"]);
        assert!(!events.contains(&VoiceEvent::SpeechStart));
    }

    #[test]
    fn a_mention_at_rest_opens_nothing() {
        assert_eq!(events("Jarvis a dit qu'il pleuvrait", Listen::Names), []);
    }

    #[test]
    fn in_a_conversation_every_utterance_is_a_request() {
        let events = events("il fait beau", Listen::Requests);
        assert_eq!(events.first(), Some(&VoiceEvent::SpeechStart));
        assert!(!events.contains(&VoiceEvent::Wake));
        assert_eq!(finals(&events), ["il fait beau"]);
    }

    #[test]
    fn in_a_conversation_a_call_opens_the_window_again() {
        let events = events("Jarvis, mets de la musique", Listen::Requests);
        assert!(events.contains(&VoiceEvent::Wake));
        assert_eq!(finals(&events), ["Jarvis, mets de la musique"]);
    }
}
