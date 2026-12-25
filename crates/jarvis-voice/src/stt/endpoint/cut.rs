//! An utterance the push-to-talk key ends: the audio stops on the last word,
//! with none of the silence that ends an utterance otherwise.

use std::time::Duration;

use super::Endpointer;
use crate::stt::ports::{SttEngine, SttError};
use crate::vad::{SAMPLE_RATE, samples_in};

/// Silence given to the recognizer after audio cut on a word. sherpa-onnx
/// decodes whole chunks only, even once its input is finished (`IsReady` of
/// `online-recognizer-transducer-nemo-impl.h`, 2.0.3): without it, the words
/// of the last chunk, up to 1.12 s with Nemotron, are never read. One chunk,
/// and the frames the model reads around it.
const CLOSING_SILENCE: Duration = Duration::from_millis(1_250);

impl<E: SttEngine> Endpointer<E> {
    /// Gives the recognizer [`CLOSING_SILENCE`], and takes the words it was
    /// still holding.
    pub(super) fn close_on_silence(&mut self, end: u64) -> Result<(), SttError> {
        let silence = vec![0.0; samples_in(CLOSING_SILENCE, SAMPLE_RATE).unwrap_or(0)];
        for transcript in self.engine.accept(&silence)? {
            self.utterance.take(transcript, end);
        }
        Ok(())
    }
}
