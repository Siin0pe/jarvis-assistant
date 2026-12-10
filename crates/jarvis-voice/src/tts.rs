//! Speech synthesis: the sentence queue ([`Speaker`]) between the core's
//! `tts.speak` and the loudspeaker, and its stop, `tts.stop` (spec §6.1,
//! EF-04, EF-05).
//!
//! The queue sees the voice through [`TtsEngine`] and the loudspeaker
//! through [`AudioOutput`], so tests run with fakes: CI machines have no
//! sound device; [`SystemOutput`] is the loudspeaker. The engine is [`Voices`]
//! (JAR-99): the voice of each language from the [`VoiceCatalog`] that
//! `models.lock` lists, run by its own engine — Kyutai's Pocket TTS by
//! default, VITS through sherpa-onnx (ADR-0042, ADR-0032, ADR-0035) — and
//! warmed up as it loads.

mod engine;
mod output;
mod ports;
mod speaker;
mod voices;

pub use engine::{SherpaSettings, StartedVoices, VoiceSwitch, Voices};
pub use output::SystemOutput;
pub use ports::{AudioOutput, OutputError, Speech, TtsEngine, TtsError};
pub use speaker::{Speaker, SpeakerError, SpeakerSettings};
pub use voices::{CatalogVoice, VoiceCatalog, VoiceSetupError};
