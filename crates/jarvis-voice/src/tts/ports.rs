//! What the sentence queue needs from outside: a voice engine and an audio
//! output.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use jarvis_protocol::Lang;

/// Speech of one sentence: mono samples in `[-1, 1]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Speech {
    /// The samples.
    pub samples: Vec<f32>,
    /// Their rate, in hertz.
    pub sample_rate: u32,
}

/// Why a sentence could not be synthesized.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TtsError {
    /// No voice is set for this language.
    #[error("no voice for {lang:?}")]
    NoVoice {
        /// The language asked for.
        lang: Lang,
    },
    /// The engine failed. The message never quotes the sentence: it is the
    /// answer's content, which logs never hold (ENF-10).
    #[error("speech synthesis failed: {0}")]
    Synthesis(String),
}

/// A voice engine: text to speech, one sentence at a time (spec §6.1).
///
/// The [`Speaker`](crate::Speaker) calls it on a thread of its own, so a call may block for
/// as long as the synthesis takes.
pub trait TtsEngine: Send {
    /// Synthesizes one sentence with the voice of `lang`.
    ///
    /// # Errors
    ///
    /// A [`TtsError`] when no voice speaks `lang` or the engine fails.
    fn synthesize(&mut self, text: &str, lang: Lang) -> Result<Speech, TtsError>;
}

/// Why the audio output could not play.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum OutputError {
    /// The device is missing or failed.
    #[error("audio output: {0}")]
    Device(String),
}

/// Where speech is heard: the loudspeaker, or a fake in tests.
pub trait AudioOutput: Send {
    /// Plays `speech`, blocking until its last sample is handed to the
    /// device, or until `stop` is raised. The device's own buffer may still
    /// be sounding when it returns: that is what lets the next sentence
    /// follow without a gap. It checks `stop` at least every
    /// 10 ms of audio: speech stops within 100 ms of `tts.stop()` (§6.1).
    ///
    /// # Errors
    ///
    /// An [`OutputError`] when the device fails.
    fn play(&mut self, speech: &Speech, stop: &StopSignal) -> Result<(), OutputError>;
}

/// Tells an [`AudioOutput`] to stop playing at once. Raised when the
/// [`Speaker`](crate::Speaker) is dropped.
#[derive(Debug, Clone, Default)]
pub struct StopSignal(Arc<AtomicBool>);

impl StopSignal {
    /// Whether playback must stop.
    #[must_use]
    pub fn is_raised(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    pub(crate) fn raise(&self) {
        self.0.store(true, Ordering::Release);
    }
}
