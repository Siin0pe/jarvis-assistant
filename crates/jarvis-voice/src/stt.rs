//! Speech recognition: the [`SttEngine`] port and its streaming transducer.
//!
//! An engine takes 16 kHz mono samples as the microphone gives them and
//! returns what it recognized since the last call: partial transcripts that
//! replace each other, then a final one that closes the utterance. The
//! transcription bench (JAR-85) chose a streaming transducer run by
//! sherpa-onnx ([`StreamingTransducer`]); the rest of the chain (end of
//! utterance, `voice.final`) is JAR-96 and JAR-97.

mod transducer;

use std::path::PathBuf;

use jarvis_protocol::Lang;

pub use transducer::{StreamingTransducer, TransducerFiles, TransducerSettings};

/// Text recognized so far in the current utterance.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Transcript {
    /// The text, as the engine writes it, without the model's tags.
    pub text: String,
    /// Whether the utterance is over: its text will not change.
    pub is_final: bool,
    /// The language the model says it heard, when it says one.
    pub lang: Option<Lang>,
}

/// A speech recognizer fed with the microphone's audio.
pub trait SttEngine {
    /// Takes the next samples, at 16 kHz mono in `[-1, 1]`, and returns the
    /// transcripts produced since the last call, in order.
    ///
    /// # Errors
    ///
    /// When the engine fails.
    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Transcript>, SttError>;

    /// The audio is over: returns the last transcripts, all final, and
    /// starts afresh for the next audio.
    ///
    /// # Errors
    ///
    /// When the engine fails.
    fn finish(&mut self) -> Result<Vec<Transcript>, SttError>;
}

/// Why a speech recognizer could not start or run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SttError {
    /// A file of the model is missing.
    #[error("speech recognition model file not found: {}", path.display())]
    ModelNotFound {
        /// The missing file, or the folder that should hold it.
        path: PathBuf,
    },
    /// sherpa-onnx takes paths as UTF-8 strings.
    #[error("speech recognition model path is not valid UTF-8: {}", path.display())]
    PathNotUtf8 {
        /// The path.
        path: PathBuf,
    },
    /// A setting outside its range, found before loading the model.
    #[error("invalid speech recognition settings: {reason}")]
    InvalidSettings {
        /// Which setting, and the range it must be in.
        reason: &'static str,
    },
    /// sherpa-onnx refused the model. It writes the cause to its standard
    /// error only, so this error cannot carry it.
    #[error("sherpa-onnx refused the speech recognition model in {}", path.display())]
    Refused {
        /// The model's folder.
        path: PathBuf,
    },
}
