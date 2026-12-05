//! Jarvis voice and listening.
//!
//! The voice chain runs its models through [sherpa-onnx], linked statically
//! with the ONNX Runtime it ships ([ADR-0025]). So far the crate holds speech
//! detection ([`SileroVad`], JAR-81), microphone capture ([`AudioCapture`],
//! 16 kHz mono, JAR-92), the sound levels for the orb ([`Levels`]) and the
//! sentence queue of speech synthesis ([`Speaker`], JAR-100); it will host
//! the wake word (JAR-12), speech recognition (JAR-13), the Piper engine
//! (JAR-99) and the `ListenController` (JAR-15).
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
//! The listening thread reads the microphone and measures its level while
//! the HUD is visible:
//!
//! ```
//! use std::time::{Duration, Instant};
//!
//! use jarvis_voice::{AudioCapture, CaptureSettings, Levels, SystemAudio};
//!
//! let levels = Levels::new();
//! let mut meter = levels.input_meter();
//! levels.set_reported(true); // `report_levels(true)`: the HUD is visible
//!
//! let settings = CaptureSettings { device: None, buffer: Duration::from_secs(1) };
//! match AudioCapture::start(&SystemAudio, &settings) {
//!     Ok(mut capture) => {
//!         let mut samples = Vec::new();
//!         match capture.read(&mut samples) {
//!             Ok(_) => meter.feed(&samples, Instant::now()),
//!             // Unplugged: `voice.health` says so, typed requests still work.
//!             Err(error) => println!("{:?}", error.health()),
//!         }
//!     }
//!     // No microphone on this machine.
//!     Err(error) => println!("{:?}", error.health()),
//! }
//! ```
//!
//! [sherpa-onnx]: https://github.com/k2-fsa/sherpa-onnx
//! [ADR-0025]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0025-sherpa-onnx-static-libraries.md

mod capture;
mod levels;
mod tts;
mod vad;

pub use capture::{
    AudioBackend, AudioCapture, CaptureError, CaptureSettings, InputDevice, ReadReport, SampleSink,
    StopReporter, StreamFormat, SystemAudio,
};
pub use levels::{InputMeter, LEVELS_INTERVAL, Levels};
pub use tts::{
    AudioOutput, OutputError, Speaker, SpeakerError, SpeakerSettings, Speech, StopSignal,
    TtsEngine, TtsError,
};
pub use vad::{SAMPLE_RATE, SileroVad, SileroVadSettings, SpeechSegment, VadError};
