//! The wake on the name « Jarvis » at rest (spec §6.1, ADR-0080): the
//! listening thread transcribes each utterance the speech detector finds,
//! and the transcript says whether Jarvis was called or only spoken of
//! ([`Addressing`]): only a call is to emit `voice.wake` (the listening
//! thread applies it).

mod address;

pub use address::{Addressing, REQUEST_CHARS, REQUEST_CHARS_AT_HEAD};
