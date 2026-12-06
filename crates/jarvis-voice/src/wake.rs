//! The wake word « Jarvis » at rest (spec §6.1, JAR-94): openWakeWord's
//! three models ([`OpenWakeWord`], through ONNX Runtime, ADR-0040) behind
//! the [`WakeModel`] port, run only on the utterances the speech detector
//! finds ([`WakeListener`]), and judged with the user's sensitivity
//! ([`WakeSensitivity`], `CoreSettings::wake_threshold`), which `configure`
//! changes without a restart ([`SharedSensitivity`]).
//!
//! Layers, from the leaves: `sensitivity` and `features` import no sibling;
//! `ports` holds the port and its errors; `listener` uses the port;
//! `runtime` and `openwakeword` are the edge that names `ort`.

mod features;
mod listener;
mod openwakeword;
mod ports;
mod runtime;
mod sensitivity;

pub use listener::{WakeDetected, WakeListener};
pub use openwakeword::{OpenWakeWord, WAKE_FEATURES_MODEL_ID, WAKE_WORD_MODEL_ID, WakeWordFiles};
pub use ports::{WakeError, WakeModel};
pub use runtime::ONNX_RUNTIME_LIBRARY;
pub use sensitivity::{MAX_SENSITIVITY, SharedSensitivity, WakeSensitivity};
