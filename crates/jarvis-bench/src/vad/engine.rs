//! The detectors under test, behind [`jarvis_voice::Vad`].

use std::path::{Path, PathBuf};
use std::time::Duration;

use jarvis_voice::{SileroVad, SileroVadSettings, Vad, VadError};
use serde::{Deserialize, Serialize};

use super::ten::TenVad;

/// Which detector reads the model file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum Engine {
    /// Silero VAD (v5 or v6: same inputs), through `jarvis_voice::SileroVad`,
    /// the code Jarvis runs.
    Silero,
    /// TEN VAD, a reference only: its license keeps it out of Jarvis.
    Ten,
}

impl Engine {
    /// Why a detector cannot be kept whatever it measures, for the report.
    #[must_use]
    pub fn excluded(self) -> Option<&'static str> {
        match self {
            Self::Silero => None,
            Self::Ten => Some("not kept: license (Apache-2.0 with Agora's non-compete conditions)"),
        }
    }
}

/// Settings of a detector's hysteresis, the same for every engine.
#[derive(Debug, Clone, PartialEq)]
pub struct DetectorSettings {
    /// Speech probability above which a window is speech, in `(0, 1)`.
    pub threshold: f32,
    /// Silence that ends speech.
    pub min_silence: Duration,
    /// Shortest speech.
    pub min_speech: Duration,
    /// Longest speech before sherpa-onnx cuts it.
    pub max_speech: Duration,
    /// Threads of ONNX Runtime.
    pub threads: u16,
}

impl DetectorSettings {
    fn silero(&self) -> SileroVadSettings {
        SileroVadSettings {
            threshold: self.threshold,
            min_silence: self.min_silence,
            min_speech: self.min_speech,
            max_speech: self.max_speech,
            threads: self.threads,
        }
    }
}

/// Why a detector could not start.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// Refused by Silero's own checks.
    #[error(transparent)]
    Silero(#[from] VadError),
    /// No file at the model's path.
    #[error("speech detection model not found: {}", path.display())]
    ModelNotFound {
        /// Path of the model.
        path: PathBuf,
    },
    /// sherpa-onnx takes paths as UTF-8 strings.
    #[error("speech detection model path is not valid UTF-8: {}", path.display())]
    PathNotUtf8 {
        /// Path of the model.
        path: PathBuf,
    },
    /// sherpa-onnx refused the model; it writes the cause to its standard
    /// error only.
    #[error("sherpa-onnx refused the speech detection model {}", path.display())]
    Refused {
        /// Path of the model.
        path: PathBuf,
    },
}

/// Loads `model` with `engine`.
///
/// Settings are checked by [`SileroVadSettings::check`] for both engines,
/// so a value one engine refuses is refused for the other too.
///
/// # Errors
///
/// When a setting is out of range, the model is missing, or sherpa-onnx
/// refuses it.
pub fn open(
    engine: Engine,
    model: &Path,
    settings: &DetectorSettings,
) -> Result<Box<dyn Vad>, EngineError> {
    match engine {
        Engine::Silero => Ok(Box::new(SileroVad::open(model, &settings.silero())?)),
        Engine::Ten => {
            settings.silero().check()?;
            Ok(Box::new(TenVad::open(model, settings)?))
        }
    }
}

/// The model's path as sherpa-onnx takes it.
pub(super) fn model_path(model: &Path) -> Result<&str, EngineError> {
    if !model.is_file() {
        return Err(EngineError::ModelNotFound {
            path: model.to_owned(),
        });
    }
    model.to_str().ok_or_else(|| EngineError::PathNotUtf8 {
        path: model.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> DetectorSettings {
        DetectorSettings {
            threshold: 0.5,
            min_silence: Duration::from_millis(500),
            min_speech: Duration::from_millis(250),
            max_speech: Duration::from_secs(20),
            threads: 1,
        }
    }

    #[test]
    fn ten_refuses_the_settings_silero_refuses() {
        let mut wrong = settings();
        wrong.threshold = 1.5;
        let dir = tempfile::tempdir().expect("a temporary folder");
        let model = dir.path().join("ten-vad.onnx");
        std::fs::write(&model, b"not read").expect("written");
        let Err(error) = open(Engine::Ten, &model, &wrong) else {
            panic!("accepted a threshold of 1.5");
        };
        assert!(
            matches!(error, EngineError::Silero(VadError::InvalidSettings { .. })),
            "{error:?}"
        );
    }

    #[test]
    fn a_missing_model_is_an_error_for_both() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let model = dir.path().join("none.onnx");
        assert!(matches!(
            open(Engine::Ten, &model, &settings()),
            Err(EngineError::ModelNotFound { .. })
        ));
        assert!(matches!(
            open(Engine::Silero, &model, &settings()),
            Err(EngineError::Silero(VadError::ModelNotFound { .. }))
        ));
    }

    #[test]
    fn only_ten_is_excluded() {
        assert_eq!(Engine::Silero.excluded(), None);
        assert!(
            Engine::Ten
                .excluded()
                .is_some_and(|why| why.contains("license"))
        );
    }
}
