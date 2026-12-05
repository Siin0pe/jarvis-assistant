//! Jarvis voice and listening.
//!
//! The voice chain runs its models through [sherpa-onnx], linked statically
//! with the ONNX Runtime it ships ([ADR-0025]). So far the crate holds speech
//! detection ([`SileroVad`], JAR-81); it will host microphone capture and
//! wake word (JAR-12), speech recognition (JAR-13), Piper synthesis (JAR-14)
//! and the `ListenController` (JAR-15).
//!
//! ```
//! use std::path::Path;
//! use std::time::Duration;
//!
//! use jarvis_voice::{SileroVad, SileroVadSettings, VadError};
//!
//! let settings = SileroVadSettings {
//!     threshold: 0.5,
//!     min_silence: Duration::from_millis(500),
//!     min_speech: Duration::from_millis(250),
//!     max_speech: Duration::from_secs(20),
//!     threads: 1,
//! };
//! // A missing model is an error, never a detector that hears nothing.
//! let error = SileroVad::open(Path::new("no-such-model.onnx"), &settings).unwrap_err();
//! assert!(matches!(error, VadError::ModelNotFound { .. }));
//! ```
//!
//! [sherpa-onnx]: https://github.com/k2-fsa/sherpa-onnx
//! [ADR-0025]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0025-sherpa-onnx-static-libraries.md

mod native;
mod vad;

pub use native::{NativeVersions, native_versions};
pub use vad::{SAMPLE_RATE, SileroVad, SileroVadSettings, SpeechSegment, VadError};
