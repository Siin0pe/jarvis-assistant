//! The detectors under test, behind [`jarvis_voice::Vad`].

use std::path::Path;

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

/// Loads `model` with `engine`. Both take [`SileroVadSettings`]: sherpa-onnx
/// applies the same hysteresis to both, and checks them the same way.
///
/// # Errors
///
/// When a setting is out of range, the model is missing, or sherpa-onnx
/// refuses it.
pub fn open(
    engine: Engine,
    model: &Path,
    settings: &SileroVadSettings,
) -> Result<Box<dyn Vad>, VadError> {
    Ok(match engine {
        Engine::Silero => Box::new(SileroVad::open(model, settings)?),
        Engine::Ten => Box::new(TenVad::open(model, settings)?),
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn settings() -> SileroVadSettings {
        SileroVadSettings {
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
            matches!(error, VadError::InvalidSettings { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_missing_model_is_an_error_for_both() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let model = dir.path().join("none.onnx");
        for engine in [Engine::Ten, Engine::Silero] {
            assert!(
                matches!(
                    open(engine, &model, &settings()),
                    Err(VadError::ModelNotFound { .. })
                ),
                "{engine:?}"
            );
        }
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
