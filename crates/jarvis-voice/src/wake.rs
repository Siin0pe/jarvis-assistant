//! The wake word « Jarvis » at rest (spec §6.1, JAR-94): openWakeWord's
//! three models ([`OpenWakeWord`], through ONNX Runtime, ADR-0040), and the
//! user's personal verifier when it is there (JAR-130, [`WakeStage`]), behind
//! the [`WakeModel`] port, run only on the utterances the speech detector
//! finds ([`WakeListener`]), and judged with the user's sensitivity
//! ([`WakeSensitivity`], `CoreSettings::wake_threshold`), which `configure`
//! changes without a restart ([`SharedSensitivity`]). Once it fires, the
//! transcript of the audio around it says whether Jarvis was called or only
//! spoken of ([`Addressing`], JAR-95): only a call is to emit `voice.wake`
//! (the listening thread applies it, JAR-111).
//!
//! Layers, from the leaves: `sensitivity`, `features` and `address` (a pure
//! rule on text) import no sibling;
//! `ports` holds the port and its errors, naming `sensitivity`'s stage;
//! `listener` uses the port;
//! `runtime` and `openwakeword` are the edge that names `ort`.

mod address;
mod features;
mod listener;
mod openwakeword;
mod ports;
mod runtime;
mod sensitivity;

pub use address::{Addressing, REQUEST_CHARS, REQUEST_CHARS_AT_HEAD};
pub use listener::{WakeDetected, WakeListener};
pub use openwakeword::{
    OpenWakeWord, VERIFIER_TRIGGER, WAKE_FEATURES_MODEL_ID, WAKE_VERIFIER_FILE, WAKE_WORD_MODEL_ID,
    WakeWordFiles,
};
pub use ports::{WakeError, WakeModel};
pub use runtime::onnx_runtime_library;
pub use sensitivity::{SharedSensitivity, WakeSensitivity, WakeStage};
