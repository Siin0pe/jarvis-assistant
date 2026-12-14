//! Jarvis voice benches: replay WAV files into an engine at the
//! pace of a microphone, and measure it.
//!
//! - [`corpus`]: 16 kHz mono recordings and their reference transcript.
//! - [`replay`]: the [`Recognizer`] port an engine implements, and the
//!   [`Replayer`] that gives it a recording frame by frame, in real time or
//!   faster, against a [`Clock`].
//! - [`metrics`]: word error rate on normalized text, delays of the partial
//!   and final text after the speech, real-time factor, CPU and memory.
//! - [`load`]: a background CPU load (`stress-ng --cpu N`) during a measure.
//! - [`report`]: the report, in JSON and Markdown, with the engine's and
//!   the machine's versions.
//! - [`tts`]: the speech synthesis bench: answers spoken through
//!   the sentence queue, time to the first sound and gaps between
//!   sentences.
//! - [`vad`]: the speech detection bench: speech start and end,
//!   triggers on noise, time per 32 ms frame.
//! - [`chain`]: the voice chain prototype: CPU of capture, speech
//!   detection and wake word at rest, and the delay from `tts.stop()` to
//!   silence, with a paced microphone and loudspeaker.
//! - [`echo`]: the echo cancellation bench: Jarvis's voice through
//!   a simulated room under a person's voice, echo removed and voice kept.
//! - [`samples`]: the voice test's sentence spoken with each voice of
//!   `models.lock`, the samples the release ships for the HUD.
//! - [`recordings`]: the listening chain Jarvis runs on a person's own
//!   recording sessions: wakes on the name, on traps and on the room, and
//!   the word error rate in a conversation, as counts only.
//!
//! The real engines, run by sherpa-onnx, are in [`engines`]. The [`fake`]
//! recognizer says a script at known delays: it takes the bench
//! through every step without a model. The bench hears one microphone
//! stream.
//!
//! ```
//! use std::time::Duration;
//!
//! use jarvis_bench::corpus::{Recording, Utterance};
//! use jarvis_bench::fake::ScriptedRecognizer;
//! use jarvis_bench::metrics::normalize::Lang;
//! use jarvis_bench::metrics::Summary;
//! use jarvis_bench::replay::{ManualClock, Pace, Replayer};
//!
//! let utterance = Utterance {
//!     audio: "timer.wav".into(),
//!     start: 0.5,
//!     end: 2.0,
//!     lang: Lang::Fr,
//!     text: "Mets un minuteur de 3 minutes.".into(),
//! };
//! let recording = Recording {
//!     name: "timer.wav".into(),
//!     lang: Lang::Fr,
//!     samples: vec![0.0; 40_000], // 2.5 s at 16 kHz
//!     utterances: vec![utterance],
//! };
//! // Says the reference, its final text 0.4 s after the end of speech.
//! let recordings = [recording];
//! let mut engine = ScriptedRecognizer::from_reference(&recordings, 0.1, 0.4);
//! let replayer = Replayer::new(Duration::from_millis(20), Pace::Paced { speed: 1.0 })?;
//! let results = jarvis_bench::run(&recordings, &mut engine, &replayer, &ManualClock::new())?;
//!
//! let summary = Summary::of(&results);
//! assert_eq!(summary.wer.errors(), 0);
//! let final_delay = summary.final_delay.expect("one final text");
//! assert!((final_delay.median - 0.4).abs() < 1e-6);
//! # Ok::<(), jarvis_bench::replay::ReplayError>(())
//! ```

#![forbid(unsafe_code)]
pub mod chain;
pub mod corpus;
pub mod echo;
pub mod engines;
pub mod fake;
pub mod load;
pub mod machine;
pub mod metrics;
pub mod recordings;
pub mod replay;
pub mod report;
pub mod samples;
pub mod tts;
pub mod vad;
pub mod wav;

pub use replay::{Clock, Recognizer, Replayer};

use corpus::Recording;
use metrics::RecordingResult;
use replay::{Replay, ReplayError};

/// Replays every recording into `recognizer`, in order.
///
/// Measure the engine's resources around this call only: the metrics,
/// computed after by [`score`], are not the engine's work.
///
/// # Errors
///
/// The first error of the replays: a corpus is measured whole or not at all.
pub fn replay_all(
    recordings: &[Recording],
    recognizer: &mut dyn Recognizer,
    replayer: &Replayer,
    clock: &dyn Clock,
) -> Result<Vec<Replay>, ReplayError> {
    recordings
        .iter()
        .map(|recording| replayer.run(&recording.samples, recognizer, clock))
        .collect()
}

/// Compares each replay with the reference of its recording, in order.
#[must_use]
pub fn score(recordings: &[Recording], replays: &[Replay]) -> Vec<RecordingResult> {
    recordings
        .iter()
        .zip(replays)
        .map(|(recording, replay)| metrics::evaluate(recording, replay))
        .collect()
}

/// [`replay_all`], then [`score`].
///
/// # Errors
///
/// The first error of the replays.
pub fn run(
    recordings: &[Recording],
    recognizer: &mut dyn Recognizer,
    replayer: &Replayer,
    clock: &dyn Clock,
) -> Result<Vec<RecordingResult>, ReplayError> {
    let replays = replay_all(recordings, recognizer, replayer, clock)?;
    Ok(score(recordings, &replays))
}
