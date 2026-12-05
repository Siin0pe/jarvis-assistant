//! Speech detection with Silero VAD, run by sherpa-onnx.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sherpa_onnx::{SileroVadModelConfig, VadModelConfig, VoiceActivityDetector};

/// Sample rate of the audio the detector takes: 16 kHz mono, `f32` in
/// `[-1, 1]`. Silero VAD also reads 8 kHz; the voice chain uses 16 kHz.
pub const SAMPLE_RATE: u32 = 16_000;

/// Samples per window of Silero VAD v5 at 16 kHz: the model takes no other
/// size (Silero VAD's README).
const WINDOW_SAMPLES: i32 = 512;

/// The sherpa-onnx C API counts samples in an `i32`.
const MAX_SAMPLES_PER_CALL: usize = i32::MAX as usize;

/// Settings of the detector.
///
/// No default on purpose: the values are chosen by the speech detection bench
/// (JAR-84), not here.
#[derive(Debug, Clone, PartialEq)]
pub struct SileroVadSettings {
    /// Speech probability above which a window is speech, in `(0, 1)`.
    pub threshold: f32,
    /// Silence that ends a segment.
    pub min_silence: Duration,
    /// Shortest speech kept as a segment.
    pub min_speech: Duration,
    /// Longest segment: longer speech is cut in several segments.
    pub max_speech: Duration,
    /// Threads of ONNX Runtime for this model.
    pub threads: u16,
}

impl SileroVadSettings {
    /// Refuses a value sherpa-onnx would refuse without saying why.
    fn check(&self) -> Result<(), VadError> {
        let reason = if !(self.threshold > 0.0 && self.threshold < 1.0) {
            "threshold must be between 0 and 1, both excluded"
        } else if self.min_silence.is_zero() || self.min_speech.is_zero() {
            "min_silence and min_speech must be longer than zero"
        } else if self.max_speech <= self.min_speech {
            "max_speech must be longer than min_speech"
        } else if self.threads == 0 {
            "threads must be at least 1"
        } else {
            return Ok(());
        };
        Err(VadError::InvalidSettings { reason })
    }
}

/// A stretch of speech found by the detector.
#[derive(Debug, Clone, PartialEq)]
pub struct SpeechSegment {
    /// Index of its first sample, counted from the first sample given to
    /// the detector; never negative (sherpa-onnx's type).
    pub start: i64,
    /// Its samples, at [`SAMPLE_RATE`].
    pub samples: Vec<f32>,
}

/// Why the detector could not start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum VadError {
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
    /// A setting outside its range, found before loading the model.
    #[error("invalid speech detection settings: {reason}")]
    InvalidSettings {
        /// Which setting, and the range it must be in.
        reason: &'static str,
    },
    /// sherpa-onnx refused the model, for example a file that is not an ONNX
    /// model. sherpa-onnx writes the cause to its standard error only, so
    /// this error cannot carry it.
    #[error("sherpa-onnx refused the speech detection model {}", path.display())]
    Refused {
        /// Path of the model.
        path: PathBuf,
    },
}

/// Silero VAD speech detector.
///
/// Feed it audio with [`accept`](Self::accept) and take the finished segments
/// with [`next_segment`](Self::next_segment).
pub struct SileroVad {
    detector: VoiceActivityDetector,
}

impl fmt::Debug for SileroVad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SileroVad").finish_non_exhaustive()
    }
}

impl SileroVad {
    /// Loads a Silero VAD model (`.onnx`).
    ///
    /// # Errors
    ///
    /// [`VadError::InvalidSettings`] when a setting is out of its range,
    /// [`VadError::ModelNotFound`] when `model` is not a file,
    /// [`VadError::PathNotUtf8`] when its path is not UTF-8, and
    /// [`VadError::Refused`] when sherpa-onnx refuses the model.
    pub fn open(model: &Path, settings: &SileroVadSettings) -> Result<Self, VadError> {
        settings.check()?;
        if !model.is_file() {
            return Err(VadError::ModelNotFound {
                path: model.to_owned(),
            });
        }
        let Some(model_str) = model.to_str() else {
            return Err(VadError::PathNotUtf8 {
                path: model.to_owned(),
            });
        };
        let config = VadModelConfig {
            silero_vad: SileroVadModelConfig {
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
        // The buffer keeps the audio of the segment being detected: the
        // longest one, plus the silence that ends it.
        let buffer = (settings.max_speech + settings.min_silence).as_secs_f32();
        VoiceActivityDetector::create(&config, buffer)
            .map(|detector| Self { detector })
            .ok_or_else(|| VadError::Refused {
                path: model.to_owned(),
            })
    }

    /// Feeds audio at [`SAMPLE_RATE`], mono, in `[-1, 1]`.
    pub fn accept(&mut self, samples: &[f32]) {
        for chunk in samples.chunks(MAX_SAMPLES_PER_CALL) {
            self.detector.accept_waveform(chunk);
        }
    }

    /// Ends the audio: the speech in progress becomes a segment.
    pub fn flush(&mut self) {
        self.detector.flush();
    }

    /// Whether the last windows were speech.
    #[must_use]
    pub fn is_speech(&self) -> bool {
        self.detector.detected()
    }

    /// Takes the oldest finished segment, if any.
    pub fn next_segment(&mut self) -> Option<SpeechSegment> {
        let segment = self.detector.front()?;
        let found = SpeechSegment {
            start: segment.start(),
            samples: segment.samples().to_vec(),
        };
        drop(segment);
        self.detector.pop();
        Some(found)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;
    use std::time::Duration;

    use super::{SileroVad, SileroVadSettings, VadError};

    fn settings() -> SileroVadSettings {
        SileroVadSettings {
            threshold: 0.5,
            min_silence: Duration::from_millis(500),
            min_speech: Duration::from_millis(250),
            max_speech: Duration::from_secs(20),
            threads: 1,
        }
    }

    type Change = fn(&mut SileroVadSettings);

    /// Each value is refused before the model is read: the folder holds none.
    #[test]
    fn settings_out_of_range_are_refused() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let path = dir.path().join("silero_vad.onnx");
        let cases: [(&str, Change); 7] = [
            ("threshold", |s| s.threshold = 0.0),
            ("threshold", |s| s.threshold = 1.0),
            ("threshold", |s| s.threshold = f32::NAN),
            ("min_silence", |s| s.min_silence = Duration::ZERO),
            ("min_speech", |s| s.min_speech = Duration::ZERO),
            ("max_speech", |s| s.max_speech = s.min_speech),
            ("threads", |s| s.threads = 0),
        ];
        for (name, change) in cases {
            let mut wrong = settings();
            change(&mut wrong);
            match SileroVad::open(&path, &wrong) {
                Err(VadError::InvalidSettings { reason }) => {
                    assert!(reason.contains(name), "{name}: {reason}");
                }
                other => panic!("{name}: {other:?}"),
            }
        }
    }

    #[test]
    fn missing_model_is_an_error() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let path = dir.path().join("silero_vad.onnx");
        let error = SileroVad::open(&path, &settings()).expect_err("no model");
        assert!(matches!(error, VadError::ModelNotFound { path: p } if p == path));
    }

    #[test]
    fn folder_is_not_a_model() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let error = SileroVad::open(dir.path(), &settings()).expect_err("a folder");
        assert!(matches!(error, VadError::ModelNotFound { .. }));
    }

    /// A file that is not a model reaches ONNX Runtime, linked into this test
    /// binary, which must refuse it with an error and not end the process.
    #[test]
    fn file_that_is_not_a_model_is_refused() {
        let mut file = tempfile::NamedTempFile::new().expect("a temporary file");
        file.write_all(b"not an ONNX model").expect("written");
        let error = SileroVad::open(file.path(), &settings()).expect_err("not a model");
        assert!(matches!(error, VadError::Refused { .. }), "{error:?}");
    }
}
