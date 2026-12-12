//! Speech recognition: the [`SttEngine`] port and its streaming transducer.
//!
//! An engine takes 16 kHz mono samples as the microphone gives them and
//! returns what it recognized since the last call: partial transcripts that
//! replace each other, then a final one that closes the utterance. The
//! transcription bench (JAR-85) chose a streaming transducer run by
//! sherpa-onnx, Nemotron 3.5 ASR Streaming ([`StreamingTransducer`],
//! [`STT_MODEL_ID`], [`TransducerSettings::NEMOTRON`]); JAR-96 loads it from
//! the models folder. A scripted engine stands in for it in
//! the tests of the rest of the chain (feature `mock`). The [`Endpointer`]
//! decides the end of each utterance and gives its `voice.final` (JAR-97). A short
//! word said alone that the stream gave no text for is transcribed on its
//! own ([`ShortTake`], JAR-98), a chunk per block of the stream, so the
//! listening thread never waits for it ([`ShortStep`], JAR-126), but for its
//! first 3 chunks while Jarvis speaks (JAR-165).

mod endpoint;
mod language;
mod model;
mod ports;
#[cfg(any(test, feature = "mock"))]
mod scripted;
mod short;
mod transducer;

pub use endpoint::{Block, EndpointSettings, Endpointer};
pub use model::{BLANK_PENALTY, STT_MODEL_ID, TransducerFiles, TransducerSettings};
pub use ports::{ShortStep, SttEngine, SttError, Transcript};
#[cfg(any(test, feature = "mock"))]
pub use scripted::{ScriptedStt, ScriptedUtterance};
pub use short::ShortTake;
pub use transducer::StreamingTransducer;
