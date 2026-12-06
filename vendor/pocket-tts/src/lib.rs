//! Kyutai's Pocket TTS on xn-ptts, as a library: the model code of `pocket-tts`'s Rust port
//! (`rust/src/`), vendored for Jarvis (see `../README.md`). The command, the server, the
//! downloads, the audio files and the SentencePiece tokenizer are left out.

pub mod config;
pub mod defaults;
mod download;
pub mod model;
pub mod rng;
pub mod text;
pub mod tokenizer;
pub mod weights;

pub use config::{Config, Origin};
pub use model::{LoadOptions, TtsModel, VoiceState};
