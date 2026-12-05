//! Jarvis voice benches (JAR-83): replay WAV files into an engine at the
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
//!
//! The [`fake`] recognizer says a script at known delays: it takes the bench
//! through every step without a model. Ported from Kobi's bench
//! (`kobi-bench`, same author) to one microphone stream.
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
//! let mut engine = ScriptedRecognizer::from_reference(&[&recording.utterances], 0.1, 0.4);
//! let replayer = Replayer::new(Duration::from_millis(20), Pace::Paced { speed: 1.0 })?;
//! let results = jarvis_bench::run(&[recording], &mut engine, &replayer, &ManualClock::new())?;
//!
//! let summary = Summary::of(&results);
//! assert_eq!(summary.wer.errors(), 0);
//! let final_delay = summary.final_delay.expect("one final text");
//! assert!((final_delay.median - 0.4).abs() < 1e-6);
//! # Ok::<(), jarvis_bench::replay::ReplayError>(())
//! ```

pub mod corpus;
pub mod fake;
pub mod load;
pub mod machine;
pub mod metrics;
pub mod replay;
pub mod report;
pub mod wav;

pub use replay::{Clock, Recognizer, Replayer};

use corpus::Recording;
use metrics::RecordingResult;
use replay::ReplayError;

/// Replays every recording into `recognizer`, in order, and compares each
/// replay with its reference.
///
/// # Errors
///
/// The first error of the engine: a corpus is measured whole or not at all.
pub fn run(
    recordings: &[Recording],
    recognizer: &mut dyn Recognizer,
    replayer: &Replayer,
    clock: &dyn Clock,
) -> Result<Vec<RecordingResult>, ReplayError> {
    recordings
        .iter()
        .map(|recording| {
            let replay = replayer.run(&recording.samples, recognizer, clock)?;
            Ok(metrics::evaluate(recording, &replay))
        })
        .collect()
}
