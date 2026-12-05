//! Silero VAD and speech detector settings of the replayed tests and the
//! CPU example. Shared through `#[path]`.

use std::time::Duration;

use jarvis_voice::{SileroVadSettings, SpeechDetectorSettings};

/// sherpa-onnx's defaults for Silero VAD (`silero-vad-model-config.h`): the
/// tests check the build, the model and the detector; the bench (JAR-84)
/// chooses values.
pub(crate) fn vad_settings() -> SileroVadSettings {
    SileroVadSettings {
        threshold: 0.5,
        min_silence: Duration::from_millis(500),
        min_speech: Duration::from_millis(250),
        max_speech: Duration::from_secs(20),
        threads: 1,
    }
}

/// The tests' own values, not the bench's. `pre_speech` covers what
/// sherpa-onnx counts back itself: `min_speech` and two windows (314 ms),
/// plus a margin.
pub(crate) fn detector_settings() -> SpeechDetectorSettings {
    SpeechDetectorSettings {
        history: Duration::from_secs(10),
        pre_speech: Duration::from_millis(500),
    }
}
