//! Speech recognition: the [`SttEngine`] port and its streaming transducer.
//!
//! An engine takes 16 kHz mono samples as the microphone gives them and
//! returns what it recognized since the last call: partial transcripts that
//! replace each other, then a final one that closes the utterance. The
//! transcription bench chose a streaming transducer run by
//! sherpa-onnx, Nemotron 3.5 ASR Streaming ([`StreamingTransducer`],
//! [`STT_MODEL_ID`], [`TransducerSettings::NEMOTRON`]), loaded from
//! the models folder. A scripted engine stands in for it in
//! the tests of the rest of the chain (feature `mock`). The [`Endpointer`]
//! decides the end of each utterance and gives its `voice.final`. A short
//! word said alone that the stream gave no text for is transcribed on its
//! own ([`ShortTake`]), a chunk per block of the stream, so the
//! listening thread never waits for it ([`ShortStep`]), but for its
//! first 3 chunks while Jarvis speaks. The medium and heavy recognition
//! models add a second pass ([`SecondPass`], [`TwoPass`]): an offline model
//! transcribes a request's whole audio again once it has ended (ADR-0244).

mod endpoint;
mod model;
mod ports;
#[cfg(any(test, feature = "mock"))]
mod scripted;
mod second_pass;
mod short;
mod transducer;
mod two_pass;

pub(crate) use endpoint::ms_at;
pub use endpoint::{Block, EndpointSettings, Endpointer};
pub use model::{
    BEAM_PATHS, BLANK_PENALTY, NAME_BOOST_SCORE, STT_MODEL_ID, TransducerFiles, TransducerSettings,
};
pub use ports::{ShortStep, SttEngine, SttError, Transcript};
#[cfg(any(test, feature = "mock"))]
pub use scripted::{ScriptedStt, ScriptedUtterance};
pub use second_pass::{SECOND_PASS_THREADS, SecondPass};
pub use short::{ShortTake, ShortWord};
pub use transducer::StreamingTransducer;
pub use two_pass::{Retranscriber, TwoPass};
