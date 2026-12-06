//! TEN VAD through sherpa-onnx, measured as a reference only.
//!
//! Not kept for Jarvis: its license adds Agora's non-compete conditions to
//! Apache-2.0 (« You may not Deploy the ten-vad in a way that competes with
//! Agora's offerings », TEN-framework/ten-vad `LICENSE`), so it is not an
//! open source license Jarvis can ship. It lives in the bench, never in
//! `jarvis-voice`.
//!
//! sherpa-onnx applies the same hysteresis as for Silero
//! (`ten-vad-model.cc`, v2.0.3): start above `threshold` for `min_speech`,
//! go on above `threshold - 0.15`, end after `min_silence`. Its window is
//! 256 samples (16 ms, `ten-vad-model-config.h`): each 32 ms frame is two
//! windows.

use std::fmt;
use std::path::Path;

use jarvis_voice::{Frame, SAMPLE_RATE, Vad};
use sherpa_onnx::{TenVadModelConfig, VadModelConfig, VoiceActivityDetector};

use super::engine::{DetectorSettings, EngineError};

/// Samples per window of TEN VAD at 16 kHz, sherpa-onnx's default.
const WINDOW_SAMPLES: i32 = 256;

/// TEN VAD, run by sherpa-onnx.
pub(super) struct TenVad {
    detector: VoiceActivityDetector,
}

impl fmt::Debug for TenVad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TenVad").finish_non_exhaustive()
    }
}

impl TenVad {
    /// Loads `ten-vad.onnx`.
    ///
    /// # Errors
    ///
    /// When the model is missing, its path is not UTF-8, or sherpa-onnx
    /// refuses it.
    pub(super) fn open(model: &Path, settings: &DetectorSettings) -> Result<Self, EngineError> {
        let model_str = super::engine::model_path(model)?;
        let config = VadModelConfig {
            ten_vad: TenVadModelConfig {
                model: Some(model_str.to_owned()),
                threshold: settings.threshold,
                min_silence_duration: settings.min_silence.as_secs_f32(),
                min_speech_duration: settings.min_speech.as_secs_f32(),
                window_size: WINDOW_SAMPLES,
                max_speech_duration: settings.max_speech.as_secs_f32(),
            },
            sample_rate: SAMPLE_RATE.cast_signed(),
            num_threads: i32::from(settings.threads),
            provider: Some("cpu".to_owned()),
            ..VadModelConfig::default()
        };
        let buffer = (settings.max_speech + settings.min_silence).as_secs_f32();
        VoiceActivityDetector::create(&config, buffer)
            .map(|detector| Self { detector })
            .ok_or_else(|| EngineError::Refused {
                path: model.to_owned(),
            })
    }
}

impl Vad for TenVad {
    fn detect(&mut self, frame: &Frame) -> bool {
        self.detector.accept_waveform(frame);
        let speech = self.detector.detected();
        // Finished segments are queued with their audio: drop them, as
        // `jarvis_voice::SileroVad` does.
        self.detector.clear();
        speech
    }

    fn reset(&mut self) {
        self.detector.reset();
    }
}
