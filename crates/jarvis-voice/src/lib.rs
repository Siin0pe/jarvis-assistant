//! Jarvis voice and listening.
//!
//! The voice chain runs its models through [sherpa-onnx], linked statically
//! with the ONNX Runtime it ships ([ADR-0025]). So far the crate holds
//! microphone capture ([`AudioCapture`], 16 kHz mono, JAR-92), the sound
//! levels for the orb ([`Levels`]), speech detection (a [`SpeechDetector`]
//! that reads a [`Vad`] in 32 ms frames and keeps the last seconds of audio,
//! with Silero VAD as the model, v6.3 since the bench of JAR-84
//! ([ADR-0033]): [`SileroVad`], JAR-81, JAR-93), the sentence queue of
//! speech synthesis ([`Speaker`], JAR-100) with its voice engine
//! ([`Voices`], the voices of `models.lock` by language, JAR-99), whose
//! threads run above other programs ([`ThreadPriority`]), a streaming
//! speech recognizer ([`StreamingTransducer`] behind [`SttEngine`], JAR-85),
//! loaded with the model and settings of its bench (JAR-96), whose
//! [`Endpointer`] ends each utterance and gives its `voice.final` (JAR-97),
//! with the filter that tells Jarvis's own voice from the user in its
//! transcripts ([`EchoFilter`], JAR-104), echo cancellation
//! ([`EchoCanceller`], fed by an [`EchoTap`] on the speaker's output,
//! JAR-103), and the wake word ([`WakeListener`] running
//! [`OpenWakeWord`]'s models through ONNX Runtime only on the speech the
//! detector finds, with the user's [`WakeSensitivity`], JAR-94), whose transcript tells a
//! call to Jarvis from a mention of him ([`Addressing`], JAR-95).
//! [`VoiceServiceClient`] wires the chain behind the core's `VoiceLink` port
//! (JAR-110), on the parts [`SystemVoice`] opens; its listening thread runs
//! the canceller, the wake word, the recognizer and the echo filter, and
//! gives `voice.wake`, `voice.final` and the barge-in (JAR-111). The
//! listening states are the core's (`ListenController`, JAR-106), which
//! tells the chain each one through `VoiceLink`.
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
//! use std::time::Duration;
//!
//! use jarvis_voice::{AudioCapture, CaptureSettings, Clock as _, Levels, SystemAudio, SystemClock};
//!
//! let levels = Levels::new();
//! let mut meter = levels.input_meter();
//! levels.set_reported(true); // `report_levels(true)`: the HUD is visible
//! let clock = SystemClock::start();
//!
//! let settings = CaptureSettings { device: None, buffer: Duration::from_secs(1) };
//! match AudioCapture::start(&SystemAudio, &settings) {
//!     Ok(mut capture) => {
//!         let mut samples = Vec::new();
//!         match capture.read(&mut samples) {
//!             Ok(_) => meter.feed(&samples, clock.now()),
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
//! [ADR-0033]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0033-silero-vad-v6.md

mod aec;
mod answer;
mod capture;
pub mod clock;
mod echo;
mod history;
mod kernels;
mod levels;
mod priority;
mod resample;
mod service;
mod silero;
mod speech;
mod stt;
#[cfg(test)]
mod test_signal;
mod tts;
mod vad;
mod wake;
mod words;

pub use aec::{
    CancellerSettings, EchoCanceller, EchoReference, EchoTap, ReferenceError, ReferenceReader,
};
pub use answer::{JarvisVoice, ShortAnswer};
pub use capture::{
    AudioBackend, AudioCapture, CaptureError, CaptureSettings, InputDevice, ReadReport, SampleSink,
    StopReporter, StreamFormat, SystemAudio,
};
pub use clock::{Clock, SteppedClock, SystemClock, Worker, WorkerGuard};
pub use echo::{EchoError, EchoFilter, EchoSettings, Heard, SHORT_PHRASE_WORDS};
pub use history::{AudioHistory, HistoryError};
pub use kernels::{CpuFeatures, int8_kernels_usable};
pub use levels::{InputMeter, LEVELS_INTERVAL, Levels};
pub use priority::{Priority, PriorityError, Raised, SystemPriority, ThreadPriority, VOICE_NICE};
pub use service::{
    ListeningParts, LoadRecognizer, OpenOutput, SpeechParts, SystemVoice, VoiceParts,
    VoiceServiceClient, VoiceStartError, WakeWord,
};
pub use silero::{SileroVad, SileroVadSettings, VadError};
pub use speech::{SpeechDetector, SpeechDetectorSettings, SpeechEvent};
pub use stt::{
    Block, EndpointSettings, Endpointer, STT_MODEL_ID, ShortStep, ShortTake, StreamingTransducer,
    SttEngine, SttError, Transcript, TransducerFiles, TransducerSettings,
};
#[cfg(any(test, feature = "mock"))]
pub use stt::{ScriptedStt, ScriptedUtterance};
pub use tts::{
    AudioOutput, CatalogVoice, OutputError, SherpaSettings, Speaker, SpeakerError, SpeakerSettings,
    Speech, StartedVoices, SystemOutput, TtsEngine, TtsError, VoiceCatalog, VoiceSetupError,
    VoiceSwitch, Voices,
};
pub use vad::{FRAME_SAMPLES, Frame, SAMPLE_RATE, Vad};
pub use wake::{
    Addressing, OpenWakeWord, REQUEST_CHARS, REQUEST_CHARS_AT_HEAD, SharedSensitivity,
    WAKE_FEATURES_MODEL_ID, WAKE_VERIFIER_FILE, WAKE_WORD_MODEL_ID, WakeDetected, WakeError,
    WakeListener, WakeModel, WakeSensitivity, WakeStage, WakeWordFiles, onnx_runtime_library,
};
pub use words::normalize_words;
