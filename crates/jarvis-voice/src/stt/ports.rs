//! What speech recognition gives and needs: the [`SttEngine`] port, its
//! [`Transcript`] and its errors.

use std::path::PathBuf;

use jarvis_protocol::Lang;

/// Text recognized so far in the current utterance.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Transcript {
    /// The text, as the engine writes it, without the model's tags.
    pub text: String,
    /// Whether the utterance is over: its text will not change.
    pub is_final: bool,
    /// The language tag the model wrote, if any. Jarvis reads none: it
    /// transcribes in the language of the settings
    /// ([`SttEngine::set_language`]); the bench counts the tags.
    pub lang: Option<Lang>,
}

/// A speech recognizer fed with the microphone's audio.
///
/// An engine computes only inside its calls and owns no thread of its own:
/// at rest nothing feeds it, so it costs no processor time (ENF-02). The
/// listening loop feeds it only after the wake word or during a
/// conversation.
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

    /// Starts afresh, as at the start of an utterance: the audio and the
    /// text not yet final are dropped, never returned. The listening loop
    /// calls it when speech starts after a silence it did not feed to the
    /// engine (wake word, new turn of a conversation), so an earlier
    /// sentence cannot leak into the new one.
    fn reset(&mut self);

    /// Transcribes in `lang`, the user's language setting, the stream under
    /// way and every next one: the model is told the language, never left
    /// to guess it, so a short word heard alone (« stop ») is written in
    /// that language, never in another one the model knows.
    fn set_language(&mut self, lang: Lang);

    /// Starts transcribing `take` on its own, apart from the stream, which
    /// it leaves as it is: a short take of speech the stream gave no text
    /// for, such as « oui » or « stop » said alone. `lang` is the
    /// user's language: a lone word gives the model too little to tell, and
    /// left to guess, Nemotron hears none of the French « oui » of the
    /// short-word clips. A take under way is replaced.
    ///
    /// Decodes nothing: [`step_short`](SttEngine::step_short) does, a piece
    /// at a time, so the listening thread goes on reading the microphone
    /// meanwhile. [`reset`](SttEngine::reset) drops the take too.
    fn start_short(&mut self, take: &[f32], lang: Lang);

    /// Decodes at most one piece of the short take under way (one chunk of
    /// the model), as long as one piece of the stream, and says whether it
    /// is over. With no take under way, [`ShortStep::Done`] with `None`.
    ///
    /// # Errors
    ///
    /// When the engine fails; the take is then dropped.
    fn step_short(&mut self) -> Result<ShortStep, SttError>;

    /// Drops the short take under way, if any, without decoding the rest.
    fn cancel_short(&mut self);

    /// Transcribes `audio`, a whole utterance that has ended, again with a
    /// second, more accurate model, in `lang` (ADR-0100). `None` when the
    /// engine has no second pass, or the second pass heard no word: the
    /// stream's text stands.
    fn retranscribe(&mut self, _audio: &[f32], _lang: Lang) -> Option<String> {
        None
    }
}

/// Where the transcription of a short take stands, after one
/// [`SttEngine::step_short`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortStep {
    /// Audio is left to decode: step again with the next block.
    Pending,
    /// Over: the text heard, or `None` when no word was heard in the take
    /// (or no take was under way).
    Done(Option<Transcript>),
}

/// A boxed engine recognizes as the engine it holds: the listening thread
/// runs whichever engine the voice parts load.
impl<E: SttEngine + ?Sized> SttEngine for Box<E> {
    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Transcript>, SttError> {
        (**self).accept(samples)
    }

    fn finish(&mut self) -> Result<Vec<Transcript>, SttError> {
        (**self).finish()
    }

    fn reset(&mut self) {
        (**self).reset();
    }

    fn set_language(&mut self, lang: Lang) {
        (**self).set_language(lang);
    }

    fn start_short(&mut self, take: &[f32], lang: Lang) {
        (**self).start_short(take, lang);
    }

    fn step_short(&mut self) -> Result<ShortStep, SttError> {
        (**self).step_short()
    }

    fn cancel_short(&mut self) {
        (**self).cancel_short();
    }

    fn retranscribe(&mut self, audio: &[f32], lang: Lang) -> Option<String> {
        (**self).retranscribe(audio, lang)
    }
}

/// Why a speech recognizer could not start or run.
///
/// Not `Clone` nor `PartialEq`: [`SttError::Io`] keeps the system's error.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SttError {
    /// A file of the model is missing.
    #[error("speech recognition model file not found: {}", path.display())]
    ModelNotFound {
        /// The missing file, or the folder that should hold it.
        path: PathBuf,
    },
    /// The model's folder or its token table exists but cannot be read:
    /// access refused, a disk error, a file in a folder's place. Only a
    /// file or folder that is not there is [`SttError::ModelNotFound`], so
    /// the user looks for the right cause.
    #[error("cannot read the speech recognition model's {}", path.display())]
    Io {
        /// The folder or the file.
        path: PathBuf,
        /// The system's error.
        #[source]
        source: std::io::Error,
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
