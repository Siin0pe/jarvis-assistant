//! Echo cancellation: Jarvis does not hear itself (spec §6.1, JAR-103).
//!
//! ```text
//! Speaker ──► EchoTap ──► loudspeaker
//!               │ EchoReference (16 kHz, wait-free ring)
//!               ▼
//! AudioCapture::read ──► EchoCanceller::process ──► SpeechDetector::push
//! ```
//!
//! The [`EchoTap`] copies each sentence the speaker plays into the
//! [`EchoReference`]; the [`EchoCanceller`] removes it from the microphone
//! with WebRTC's AEC3 ([`sonora`], [ADR-0036]) while Jarvis speaks and for a
//! short tail after, and passes the microphone as it is the rest of the
//! time.
//!
//! [ADR-0036]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0036-echo-cancellation-aec3.md

mod canceller;
mod reference;
mod tap;

pub use canceller::{CancellerSettings, EchoCanceller};
pub use reference::{EchoReference, ReferenceError, ReferenceReader};
pub use tap::EchoTap;
