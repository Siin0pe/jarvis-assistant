//! Speech detection with Silero VAD, run by sherpa-onnx: v6.3, chosen over
//! v5 by the bench of JAR-84 (ADR-0033); both take the same inputs.
//!
//! sherpa-onnx applies the hysteresis (`silero-vad-model.cc`, v2.0.3):
//! speech starts once frames stay above `threshold` for `min_speech`, goes
//! on while frames stay above `threshold - 0.15` (its `neg_threshold`,
//! which its C API does not expose), and ends after `min_silence` below
//! `threshold`.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sherpa_onnx::{SileroVadModelConfig, VadModelConfig, VoiceActivityDetector};

use crate::vad::{FRAME_SAMPLES, Frame, SAMPLE_RATE, Vad, samples_in};

/// Samples per window of Silero VAD (v5 and v6) at 16 kHz: one [`Frame`].
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "512 fits in an i32"
)]
const WINDOW_SAMPLES: i32 = FRAME_SAMPLES as i32;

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
    /// Longest speech: sherpa-onnx cuts longer speech, and the speech
    /// detector then reports an end and a new start.
    pub max_speech: Duration,
    /// Threads of ONNX Runtime for this model.
    pub threads: u16,
}

impl SileroVadSettings {
    /// Refuses a value sherpa-onnx would refuse without saying why.
    ///
    /// [`SileroVad::open`] runs it first; other detectors with the same
    /// hysteresis (the bench's TEN VAD, JAR-84) run it too.
    ///
    /// # Errors
    ///
    /// [`VadError::InvalidSettings`], naming the setting and its range.
    pub fn check(&self) -> Result<(), VadError> {
        let reason = if !(self.threshold > 0.0 && self.threshold < 1.0) {
            "threshold must be between 0 and 1, both excluded"
        } else if self.min_silence.is_zero() || self.min_speech.is_zero() {
            "min_silence and min_speech must be longer than zero"
        } else if self.max_speech <= self.min_speech {
            "max_speech must be longer than min_speech"
        } else if samples_in(
            self.max_speech.saturating_add(self.min_silence),
            SAMPLE_RATE,
        )
        .is_none()
        {
            // The detector keeps the speech under way and the silence that
            // ends it, in samples: a buffer that a `usize` cannot count
            // cannot be allocated either.
            "max_speech and min_silence must fit in the detector's buffer"
        } else if self.threads == 0 {
            "threads must be at least 1"
        } else {
            return Ok(());
        };
        Err(VadError::InvalidSettings { reason })
    }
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

/// Silero VAD speech detector (v6.3, ADR-0033; v5 reads the same way), the
/// [`Vad`] Jarvis runs.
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
        // longest one, plus the silence that ends it. `check` has refused a
        // sum that does not fit.
        let buffer = settings
            .max_speech
            .saturating_add(settings.min_silence)
            .as_secs_f32();
        VoiceActivityDetector::create(&config, buffer)
            .map(|detector| Self { detector })
            .ok_or_else(|| VadError::Refused {
                path: model.to_owned(),
            })
    }
}

impl Vad for SileroVad {
    fn detect(&mut self, frame: &Frame) -> bool {
        self.detector.accept_waveform(frame);
        let speech = self.detector.detected();
        // sherpa-onnx queues each finished segment with its audio; the
        // speech detector keeps its own history, so drop them.
        self.detector.clear();
        speech
    }

    fn reset(&mut self) {
        self.detector.reset();
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;
    use std::time::Duration;

    use super::{SileroVad, SileroVadSettings, VadError};
    use crate::vad::{FRAME_SAMPLES, Vad};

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
        let cases: [(&str, Change); 9] = [
            ("threshold", |s| s.threshold = 0.0),
            ("threshold", |s| s.threshold = 1.0),
            ("threshold", |s| s.threshold = f32::NAN),
            ("min_silence", |s| s.min_silence = Duration::ZERO),
            ("min_speech", |s| s.min_speech = Duration::ZERO),
            ("max_speech", |s| s.max_speech = s.min_speech),
            // A buffer of the speech and its end silence that a `usize`
            // cannot count: refused, never an overflow panic.
            ("max_speech", |s| s.max_speech = Duration::MAX),
            ("min_silence", |s| {
                s.min_silence = Duration::MAX.saturating_sub(Duration::from_secs(1));
                s.max_speech = Duration::MAX;
            }),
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

    /// sherpa-onnx queues every finished segment with its audio: `detect`
    /// drops them, or the queue would grow with each utterance.
    #[test]
    #[ignore = "needs Silero VAD v5 and a recording: set JARVIS_TEST_SILERO_VAD and JARVIS_TEST_SPEECH_WAV"]
    fn finished_segments_are_not_kept() {
        let model = std::env::var_os("JARVIS_TEST_SILERO_VAD").expect("set JARVIS_TEST_SILERO_VAD");
        let wav = std::env::var("JARVIS_TEST_SPEECH_WAV").expect("set JARVIS_TEST_SPEECH_WAV");
        let wave = sherpa_onnx::Wave::read(&wav).expect("the recording reads");
        let mut vad = SileroVad::open(std::path::Path::new(&model), &settings()).expect("loads");
        let (mut starts, mut speaking) = (0, false);
        for frame in wave.samples().as_chunks::<FRAME_SAMPLES>().0 {
            let speech = vad.detect(frame);
            starts += usize::from(speech && !speaking);
            speaking = speech;
            assert!(vad.detector.is_empty(), "a segment is kept");
        }
        // The recording's 8 sentences went through the queue.
        assert_eq!(starts, 8);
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

    /// sherpa-onnx takes paths as UTF-8: a model whose path is not must be
    /// named as such.
    // Linux only: macOS refuses to create a file with such a name.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_model_path_that_is_not_utf8_is_refused() {
        use std::os::unix::ffi::OsStringExt as _;

        let dir = tempfile::tempdir().expect("a temporary folder");
        let mut name = b"silero-".to_vec();
        name.push(0xff);
        name.extend_from_slice(b".onnx");
        let path = dir.path().join(std::ffi::OsString::from_vec(name));
        std::fs::write(&path, b"not a model").expect("written");
        let error = SileroVad::open(&path, &settings()).expect_err("a non-UTF-8 path");
        assert!(matches!(error, VadError::PathNotUtf8 { .. }), "{error}");
    }
}
