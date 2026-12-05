//! Speech synthesis: the sentence queue ([`Speaker`]) between the core's
//! `tts.speak` and the loudspeaker, and its stop, `tts.stop` (spec §6.1,
//! EF-04, EF-05).
//!
//! The queue sees the voice through [`TtsEngine`] and the loudspeaker
//! through [`AudioOutput`], so tests run with fakes: CI machines have no
//! sound device. The engine itself (Piper, its voices and their warm-up) is
//! JAR-99.

mod ports;
mod speaker;

pub use ports::{AudioOutput, OutputError, Speech, TtsEngine, TtsError};
pub use speaker::{Speaker, SpeakerError, SpeakerSettings};
