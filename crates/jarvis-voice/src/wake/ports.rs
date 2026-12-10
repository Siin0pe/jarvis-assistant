//! What the wake word needs from a model: a score every 80 ms. Implemented
//! by [`OpenWakeWord`](crate::OpenWakeWord) with ONNX Runtime, and by fakes
//! in tests.

use std::path::PathBuf;

use super::sensitivity::WakeStage;
use crate::history::HistoryError;

/// Errors of the wake word.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum WakeError {
    /// A model file is missing.
    #[error("wake word model not found: {}", path.display())]
    ModelNotFound {
        /// The missing file.
        path: PathBuf,
    },
    /// ONNX Runtime's library could not be loaded: missing, or older than
    /// 1.31, the first release the wake word's models run on (JAR-178).
    #[error("ONNX Runtime library {}: {reason}", path.display())]
    Runtime {
        /// The library looked for.
        path: PathBuf,
        /// Why it could not be loaded.
        reason: String,
    },
    /// ONNX Runtime refused a model or failed to run it.
    #[error("wake word model {model}: {reason}")]
    Model {
        /// Which of the models.
        model: &'static str,
        /// ONNX Runtime's message.
        reason: String,
    },
    /// A model gave an output of an unexpected size: not openWakeWord's
    /// model.
    #[error("wake word model {model} gave {values} values, expected {expected}")]
    BadOutput {
        /// Which of the models.
        model: &'static str,
        /// Values it gave.
        values: usize,
        /// Values expected.
        expected: usize,
    },
    /// The audio of the utterance is no longer in the speech detector's
    /// history.
    #[error("wake word audio: {0}")]
    History(#[from] HistoryError),
}

/// A wake word model: reads 16 kHz mono audio in `[-1, 1]` and scores, every
/// 80 ms, how much the last second or so sounds like « Jarvis ».
pub trait WakeModel: Send {
    /// Reads `samples`, which follow the ones read before, and appends one
    /// score in `[0, 1]` to `scores` for each 80 ms step completed whose
    /// window is full. A step that is not complete waits for the next call.
    ///
    /// # Errors
    ///
    /// [`WakeError::Model`] or [`WakeError::BadOutput`] when a model fails.
    fn score(&mut self, samples: &[f32], scores: &mut Vec<f32>) -> Result<(), WakeError>;

    /// Forgets the audio read so far: the next sample starts a new stream.
    fn reset(&mut self);

    /// Which stage gives the scores: the threshold of a sensitivity depends
    /// on it ([`WakeStage::margin`]).
    fn stage(&self) -> WakeStage;
}
