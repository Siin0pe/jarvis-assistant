//! openWakeWord's three models through ONNX Runtime (`ort`, ADR-0040): the
//! melspectrogram and embedding Jarvis rebuilt (ADR-0037), and the « Jarvis »
//! classifier trained on their output (JAR-90), then the user's personal
//! verifier when there is one (JAR-130). The only module that names `ort`
//! with [`runtime`](super::runtime).

use std::path::{Path, PathBuf};

use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::TensorRef;

use super::features::{
    EMBEDDING, EMBEDDINGS, Embeddings, Framer, MEL_BINS, MEL_FRAMES_PER_CHUNK, MEL_WINDOW,
    MelFrames,
};
use super::ports::{WakeError, WakeModel};
use super::sensitivity::WakeStage;

/// The model of `models.lock` that holds the melspectrogram and embedding
/// models, in `<models>/<id>/` (ADR-0037).
pub const WAKE_FEATURES_MODEL_ID: &str = "jarvis-wakeword-features";

/// The model of `models.lock` that holds the « Jarvis » classifier,
/// `jarvis.onnx`, in `<models>/<id>/` (JAR-90).
pub const WAKE_WORD_MODEL_ID: &str = "jarvis-wakeword";

/// The personal verifier's file name, in the folder JAR-125 trains it into
/// (`<data>/wakeword/`). It holds the user's voice: it is never published
/// and is not in `models.lock`.
pub const WAKE_VERIFIER_FILE: &str = "jarvis-verifier.onnx";

/// Where the classifier's score lets the verifier judge: from this score up,
/// the verifier's score replaces it (openWakeWord's
/// `custom_verifier_threshold` default, `VERIFIER_TRIGGER` of
/// `scripts/wakeword/verifier.py`).
const VERIFIER_TRIGGER: f32 = 0.1;

/// The files openWakeWord runs.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WakeWordFiles {
    /// `melspectrogram.onnx`: 16-bit-scaled samples to log-mel frames.
    pub melspectrogram: PathBuf,
    /// `embedding_model.onnx`: 76 mel frames to one 96-value vector.
    pub embedding: PathBuf,
    /// The classifier: 16 vectors to a score in `[0, 1]`.
    pub classifier: PathBuf,
    /// Where the user's verifier would be: the same 16 vectors to a score.
    /// Optional: when the file does not exist, the classifier runs alone.
    pub verifier: Option<PathBuf>,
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
            verifier: None,
        }
    }

    /// The same files, with the verifier looked for in `folder`
    /// ([`WAKE_VERIFIER_FILE`]), or none.
    #[must_use]
    pub fn with_verifier_in(self, folder: Option<&Path>) -> Self {
        Self {
            verifier: folder.map(|folder| folder.join(WAKE_VERIFIER_FILE)),
            ..self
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

/// The sessions and the windows they read.
#[derive(Debug)]
struct Models {
    melspectrogram: Session,
    embedding: Session,
    classifier: Session,
    verifier: Option<Session>,
    mel: MelFrames,
    embeddings: Embeddings,
    /// The window given to a model, kept to reuse its memory.
    window: Vec<f32>,
}

impl OpenWakeWord {
    /// Loads ONNX Runtime once (see [`onnx_runtime_library`]), then the
    /// three models, and the verifier when its file exists.
    ///
    /// # Errors
    ///
    /// [`WakeError::ModelNotFound`] for a missing file (the verifier
    /// excepted), [`WakeError::Runtime`] when ONNX Runtime cannot be loaded
    /// or is older than 1.31 (JAR-178), [`WakeError::Model`] when it refuses
    /// a model, the verifier included: a verifier Jarvis cannot read is an
    /// error, never a classifier left alone without a word.
    ///
    /// [`onnx_runtime_library`]: crate::onnx_runtime_library
    pub fn open(files: &WakeWordFiles) -> Result<Self, WakeError> {
        Self::open_with_runtime_dir(files, None)
    }

    /// The same, with the bundled ONNX Runtime also looked for in
    /// `runtime_dir` (JAR-178): the folder the application puts its
    /// resources in, when it is not the executable's.
    ///
    /// # Errors
    ///
    /// The same as [`open`](Self::open).
    pub fn open_with_runtime_dir(
        files: &WakeWordFiles,
        runtime_dir: Option<&Path>,
    ) -> Result<Self, WakeError> {
        for path in [&files.melspectrogram, &files.embedding, &files.classifier] {
            if !path.is_file() {
                return Err(WakeError::ModelNotFound { path: path.clone() });
            }
        }
        let verifier = match &files.verifier {
            Some(path) => match path.try_exists() {
                Ok(true) => Some(session(path, "verifier", runtime_dir)?),
                Ok(false) => None,
                Err(error) => return Err(model_error("verifier", error)),
            },
            None => None,
        };
        let models = Models {
            melspectrogram: session(&files.melspectrogram, "melspectrogram", runtime_dir)?,
            embedding: session(&files.embedding, "embedding", runtime_dir)?,
            classifier: session(&files.classifier, "classifier", runtime_dir)?,
            verifier,
            mel: MelFrames::default(),
            embeddings: Embeddings::default(),
            window: Vec::with_capacity(EMBEDDINGS * EMBEDDING),
        };
        tracing::info!(
            verifier = models.verifier.is_some(),
            "wake word models loaded"
        );
        Ok(Self {
            framer: Framer::default(),
            models,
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
                let step: &[f32; MEL_FRAMES_PER_CHUNK * MEL_BINS] =
                    raw.try_into().map_err(|_wrong_length| {
                        bad_output("melspectrogram", raw.len(), MEL_FRAMES_PER_CHUNK * MEL_BINS)
                    })?;
                mel.extend(step);
                Ok(())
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
        let score = classify(&mut self.classifier, "classifier", &self.window)?;
        let window = &self.window;
        let score = match &mut self.verifier {
            Some(verifier) => verified(score, || classify(verifier, "verifier", window))?,
            None => score,
        };
        Ok(Some(score))
    }
}

/// The score of a 16-vector window by a classifier or the verifier.
fn classify(session: &mut Session, model: &'static str, window: &[f32]) -> Result<f32, WakeError> {
    let shape = [1, EMBEDDINGS, EMBEDDING];
    run(session, model, shape, window, |raw| match raw {
        [score] => Ok(*score),
        other => Err(bad_output(model, other.len(), 1)),
    })
}

/// openWakeWord's two stages (`combined` of `scripts/wakeword/verifier.py`):
/// where the classifier's `score` reaches [`VERIFIER_TRIGGER`], the
/// verifier's replaces it; below, the verifier is not run.
fn verified(score: f32, verify: impl FnOnce() -> Result<f32, WakeError>) -> Result<f32, WakeError> {
    if score >= VERIFIER_TRIGGER {
        verify()
    } else {
        Ok(score)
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

    fn stage(&self) -> WakeStage {
        if self.models.verifier.is_some() {
            WakeStage::Verifier
        } else {
            WakeStage::Model
        }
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
fn session(
    path: &Path,
    model: &'static str,
    runtime_dir: Option<&Path>,
) -> Result<Session, WakeError> {
    let environment = super::runtime::environment(runtime_dir)?;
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
    let output = first_output(outputs.values(), model)?;
    let (_, values) = output.try_extract_tensor::<f32>().map_err(failed)?;
    read(values)
}

/// The first output of a model, or the error that says it gave none: a
/// session that gives no output at all is no openWakeWord model, never an
/// index to panic on.
fn first_output<T>(
    mut outputs: impl Iterator<Item = T>,
    model: &'static str,
) -> Result<T, WakeError> {
    outputs.next().ok_or(WakeError::BadOutput {
        model,
        values: 0,
        expected: 1,
    })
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
        assert_eq!(files.verifier, None, "no verifier unless asked");
        let files = files.with_verifier_in(Some(Path::new("data/wakeword")));
        assert_eq!(
            files.verifier.as_deref(),
            Some(Path::new("data/wakeword/jarvis-verifier.onnx"))
        );
    }

    #[test]
    fn a_session_that_gives_no_output_is_refused_not_indexed() {
        let none = first_output(std::iter::empty::<f32>(), "classifier").unwrap_err();
        assert!(matches!(
            none,
            WakeError::BadOutput {
                model: "classifier",
                values: 0,
                expected: 1
            }
        ));
        // A model that gives one: its first output, as before.
        assert_eq!(
            first_output(std::iter::once(0.5_f32), "classifier").unwrap(),
            0.5
        );
    }

    #[test]
    fn the_verifier_judges_from_the_trigger_up() {
        let never = || -> Result<f32, WakeError> { panic!("the verifier must not run") };
        assert_eq!(verified(0.0, never).unwrap(), 0.0);
        assert_eq!(
            verified(0.099, never).unwrap(),
            0.099,
            "below: the classifier's"
        );
        assert_eq!(
            verified(0.1, || Ok(0.02)).unwrap(),
            0.02,
            "at the trigger: the verifier's"
        );
        assert_eq!(verified(0.999, || Ok(0.3)).unwrap(), 0.3, "it can refuse");
        assert_eq!(verified(0.2, || Ok(0.997)).unwrap(), 0.997, "and accept");
        let failed = verified(0.5, || Err(bad_output("verifier", 2, 1))).unwrap_err();
        assert!(matches!(
            failed,
            WakeError::BadOutput {
                model: "verifier",
                ..
            }
        ));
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
