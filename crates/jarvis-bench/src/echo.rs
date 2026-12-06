//! The echo cancellation bench (JAR-103): Jarvis's voice through a
//! simulated room, mixed with a person's voice, then cleaned by Jarvis's
//! [`EchoCanceller`](jarvis_voice::EchoCanceller) as the listening thread runs it.
//!
//! A [`Scene`] starts when Jarvis starts speaking: the microphone hears its
//! echo alone for a while, then the person speaks over it (double talk, a
//! barge-in). The bench measures how much echo is removed, the echo return
//! loss enhancement over the echo alone ([`erle_db`], ITU-T G.168's
//! definition), and how well the person's voice is kept: its level against
//! the voice alone, and the word error rate of the recognizer on the
//! cleaned audio, measured by the `stt` command on the corpora written by
//! the `echo` command. A waveform comparison would not do: AEC3's
//! suppressor applies a gain per frequency.

pub mod room;
pub mod run;
mod scene;

pub use room::Room;
pub use scene::{Mixing, Scene, cancel, erle_db, level_db};
