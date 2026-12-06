//! What a sherpa-onnx voice needs, and why it may not start: the types the
//! loaders and the engine share.

use std::path::PathBuf;

use jarvis_protocol::Lang;

/// Which model, and how to speak each language with it.
#[derive(Debug, Clone, PartialEq)]
pub enum Model {
    /// Pocket TTS int8 (sherpa-onnx's `pocket-tts-int8` archive).
    Pocket {
        /// The reference recording of each language's voice.
        voices: Vec<(Lang, PathBuf)>,
        /// Seconds of the reference recording used, from its start: each
        /// sentence starts by reading them (sherpa-onnx's default is 10).
        reference_seconds: f32,
    },
    /// Supertonic 3 int8 (sherpa-onnx's `supertonic-3-tts-int8` archive).
    Supertonic {
        /// The built-in voice (speaker id) of each language.
        voices: Vec<(Lang, u32)>,
    },
    /// A VITS voice: the folder's only `.onnx` file, its `tokens.txt`, and
    /// its `lexicon.txt` when it reads phonemes. One language per voice.
    Vits {
        /// The language the voice speaks, and its speaker id.
        voice: (Lang, u32),
    },
    /// A Kokoro voice (v1.0 and its distills): the folder's only `.onnx`
    /// file, its `tokens.txt`, `voices.bin` and the lexicon of its language.
    /// English only: Kokoro's other languages need espeak-ng.
    Kokoro {
        /// The speaker id of the English voice.
        speaker: u32,
        /// Lexicons read after the folder's own, for the words it lacks.
        extra_lexicons: Vec<PathBuf>,
    },
}

/// What a sherpa-onnx voice needs.
#[derive(Debug, Clone, PartialEq)]
pub struct SherpaSettings {
    /// Folder of the model.
    pub model_dir: PathBuf,
    /// The model and its voices.
    pub model: Model,
    /// Inference threads.
    pub threads: u32,
    /// Steps of the model's sampler: fewer is faster, more is cleaner
    /// (sherpa-onnx's default is 5).
    pub steps: u32,
}

/// Why the engine could not start.
#[derive(Debug, thiserror::Error)]
pub enum SherpaError {
    /// A model file is missing.
    #[error("missing model file {0}")]
    MissingFile(PathBuf),
    /// A model folder that exists but cannot be listed: access refused, a
    /// disk error, a file where the folder should be.
    #[error("cannot read the model folder {path}")]
    ReadFolder {
        /// The folder.
        path: PathBuf,
        /// The system's reason.
        #[source]
        source: std::io::Error,
    },
    /// A path is not UTF-8, which sherpa-onnx's C API needs.
    #[error("path is not UTF-8: {0}")]
    Path(PathBuf),
    /// A lexicon's path holds a comma, which sherpa-onnx reads as the
    /// separator of its lexicons.
    #[error("lexicon path holds a comma: {0}")]
    Comma(PathBuf),
    /// A reference recording cannot be read.
    #[error("cannot read the voice {0}")]
    Voice(PathBuf),
    /// sherpa-onnx refused the model.
    #[error("sherpa-onnx cannot load the model in {0}")]
    Load(PathBuf),
    /// A setting does not fit sherpa-onnx's C API.
    #[error("{0} is out of range")]
    OutOfRange(&'static str),
    /// The folder holds no `.onnx` file, or several.
    #[error("{0} must hold exactly one .onnx file")]
    OnnxFile(PathBuf),
    /// A speaker id the model does not have.
    #[error("speaker {sid} does not exist: the model has {speakers}")]
    Speaker {
        /// The id asked for.
        sid: u32,
        /// Speakers of the model.
        speakers: i32,
    },
}
