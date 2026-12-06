//! openWakeWord's three models through ONNX Runtime (`ort`, ADR-0040): the
//! melspectrogram and embedding Jarvis rebuilt (ADR-0037), and the « Jarvis »
//! classifier trained on their output (JAR-90). The only module that names
//! `ort` with [`runtime`](super::runtime).

use std::path::{Path, PathBuf};

use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::TensorRef;

use super::features::{
    EMBEDDING, EMBEDDINGS, Embeddings, Framer, MEL_BINS, MEL_FRAMES_PER_CHUNK, MEL_WINDOW,
    MelFrames,
};
use super::ports::{WakeError, WakeModel};

/// The model of `models.lock` that holds the melspectrogram and embedding
/// models, in `<models>/<id>/` (ADR-0037).
pub const WAKE_FEATURES_MODEL_ID: &str = "jarvis-wakeword-features";

/// The model of `models.lock` that holds the « Jarvis » classifier,
/// `jarvis.onnx`, in `<models>/<id>/` (JAR-90).
pub const WAKE_WORD_MODEL_ID: &str = "jarvis-wakeword";

/// The three files openWakeWord runs.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WakeWordFiles {
    /// `melspectrogram.onnx`: 16-bit-scaled samples to log-mel frames.
    pub melspectrogram: PathBuf,
    /// `embedding_model.onnx`: 76 mel frames to one 96-value vector.
    pub embedding: PathBuf,
    /// The classifier: 16 vectors to a score in `[0, 1]`.
    pub classifier: PathBuf,
}

impl WakeWordFiles {
    /// The files of [`WAKE_FEATURES_MODEL_ID`] and [`WAKE_WORD_MODEL_ID`] in
    /// the models folder, as `jarvis-models` installs them. Not checked here:
    /// [`OpenWakeWord::open`] says which one is missing.
    #[must_use]
    pub fn in_models(models: &Path) -> Self {
        let features = models.join(WAKE_FEATURES_MODEL_ID);
        Self {
            melspectrogram: features.join("melspectrogram.onnx"),
            embedding: features.join("embedding_model.onnx"),
            classifier: models.join(WAKE_WORD_MODEL_ID).join("jarvis.onnx"),
        }
    }
}

/// openWakeWord v0.5.1's streaming pipeline (`utils.py`, `AudioFeatures`;
/// `model.py`, `Model.predict`), one ONNX Runtime thread per model.
#[derive(Debug)]
pub struct OpenWakeWord {
    framer: Framer,
    models: Models,
}

/// The three sessions and the windows they read.
#[derive(Debug)]
struct Models {
    melspectrogram: Session,
    embedding: Session,
    classifier: Session,
    mel: MelFrames,
    embeddings: Embeddings,
    /// The window given to a model, kept to reuse its memory.
    window: Vec<f32>,
}

impl OpenWakeWord {
    /// Loads ONNX Runtime once (see [`onnx_runtime_library`]), then the
    /// three models.
    ///
    /// # Errors
    ///
    /// [`WakeError::ModelNotFound`] for a missing file,
    /// [`WakeError::Runtime`] when ONNX Runtime cannot be loaded,
    /// [`WakeError::Model`] when it refuses a model.
    ///
    /// [`onnx_runtime_library`]: crate::onnx_runtime_library
    pub fn open(files: &WakeWordFiles) -> Result<Self, WakeError> {
        for path in [&files.melspectrogram, &files.embedding, &files.classifier] {
            if !path.is_file() {
                return Err(WakeError::ModelNotFound { path: path.clone() });
            }
        }
        Ok(Self {
            framer: Framer::default(),
            models: Models {
                melspectrogram: session(&files.melspectrogram, "melspectrogram")?,
                embedding: session(&files.embedding, "embedding")?,
                classifier: session(&files.classifier, "classifier")?,
                mel: MelFrames::default(),
                embeddings: Embeddings::default(),
                window: Vec::with_capacity(EMBEDDINGS * EMBEDDING),
            },
        })
    }
}

impl Models {
    /// One 80 ms step: its mel frames, an embedding, and a score once 16
    /// embeddings are there.
    fn step(&mut self, samples: &[f32]) -> Result<Option<f32>, WakeError> {
        let shape = [1, samples.len()];
        let mel = &mut self.mel;
        run(
            &mut self.melspectrogram,
            "melspectrogram",
            shape,
            samples,
            |raw| {
                if raw.len() == MEL_FRAMES_PER_CHUNK * MEL_BINS && mel.extend(raw) {
                    Ok(())
                } else {
                    Err(bad_output(
                        "melspectrogram",
                        raw.len(),
                        MEL_FRAMES_PER_CHUNK * MEL_BINS,
                    ))
                }
            },
        )?;
        self.mel.write(&mut self.window);
        let shape = [1, MEL_WINDOW, MEL_BINS, 1];
        let vector = run(
            &mut self.embedding,
            "embedding",
            shape,
            &self.window,
            |raw| {
                <[f32; EMBEDDING]>::try_from(raw)
                    .map_err(|_wrong_length| bad_output("embedding", raw.len(), EMBEDDING))
            },
        )?;
        self.embeddings.push(&vector);
        if !self.embeddings.write(&mut self.window) {
            return Ok(None);
        }
        let shape = [1, EMBEDDINGS, EMBEDDING];
        run(
            &mut self.classifier,
            "classifier",
            shape,
            &self.window,
            |raw| match raw {
                [score] => Ok(Some(*score)),
                other => Err(bad_output("classifier", other.len(), 1)),
            },
        )
    }
}

impl WakeModel for OpenWakeWord {
    fn score(&mut self, samples: &[f32], scores: &mut Vec<f32>) -> Result<(), WakeError> {
        let mut rest = samples;
        while let Some(window) = self.framer.next(&mut rest) {
            if let Some(score) = self.models.step(window)? {
                scores.push(score);
            }
        }
        Ok(())
    }

    fn reset(&mut self) {
        self.framer = Framer::default();
        self.models.mel = MelFrames::default();
        self.models.embeddings = Embeddings::default();
    }
}

fn model_error(model: &'static str, error: impl std::fmt::Display) -> WakeError {
    WakeError::Model {
        model,
        reason: error.to_string(),
    }
}

fn bad_output(model: &'static str, values: usize, expected: usize) -> WakeError {
    WakeError::BadOutput {
        model,
        values,
        expected,
    }
}

/// A session reading `path` with one thread: the wake word runs beside the
/// speech detector at rest, and one thread keeps its cost lowest (ENF-02).
fn session(path: &Path, model: &'static str) -> Result<Session, WakeError> {
    let environment = super::runtime::environment()?;
    Session::builder(&environment)
        .map_err(|error| model_error(model, error))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|error| model_error(model, error))?
        .with_intra_threads(1)
        .map_err(|error| model_error(model, error))?
        .with_inter_threads(1)
        .map_err(|error| model_error(model, error))?
        .commit_from_file(path)
        .map_err(|error| model_error(model, error))
}

/// Runs a model on one input of shape `shape`, and reads its first output
/// with `read`, without copying it.
fn run<const N: usize, R>(
    session: &mut Session,
    model: &'static str,
    shape: [usize; N],
    input: &[f32],
    read: impl FnOnce(&[f32]) -> Result<R, WakeError>,
) -> Result<R, WakeError> {
    let failed = |error: ort::Error| model_error(model, error);
    let tensor = TensorRef::from_array_view((shape, input)).map_err(failed)?;
    let outputs = session.run(ort::inputs![tensor]).map_err(failed)?;
    let (_, values) = outputs[0].try_extract_tensor::<f32>().map_err(failed)?;
    read(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_of_models_lock_in_the_models_folder() {
        let files = WakeWordFiles::in_models(Path::new("models"));
        assert_eq!(
            files.melspectrogram,
            Path::new("models/jarvis-wakeword-features/melspectrogram.onnx")
        );
        assert_eq!(
            files.embedding,
            Path::new("models/jarvis-wakeword-features/embedding_model.onnx")
        );
        assert_eq!(
            files.classifier,
            Path::new("models/jarvis-wakeword/jarvis.onnx")
        );
    }

    #[test]
    fn a_missing_model_is_named_before_onnx_runtime_loads() {
        let dir = tempfile::tempdir().unwrap();
        let features = dir.path().join(WAKE_FEATURES_MODEL_ID);
        std::fs::create_dir_all(&features).unwrap();
        std::fs::write(features.join("melspectrogram.onnx"), b"").unwrap();
        std::fs::write(features.join("embedding_model.onnx"), b"").unwrap();
        let error = OpenWakeWord::open(&WakeWordFiles::in_models(dir.path())).unwrap_err();
        assert!(
            matches!(&error, WakeError::ModelNotFound { path } if path.ends_with("jarvis-wakeword/jarvis.onnx")),
            "{error}"
        );
    }
}
