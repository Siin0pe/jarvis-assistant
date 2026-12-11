//! Replays a recording into a speech recognizer, frame by frame, at the pace
//! of a microphone or faster.

use std::time::Duration;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::metrics::normalize::Lang;
use crate::wav::{self, SAMPLE_RATE};

pub use jarvis_voice::clock::{Clock, SystemClock};

/// A speech recognizer under test.
///
/// It gets 16 kHz mono samples as a microphone would give them, and returns
/// what it recognized since the last call. A partial hypothesis replaces the
/// previous partial one of the same utterance; a final one closes the
/// utterance and never changes.
pub trait Recognizer {
    /// What the report names: engine, model, version and threads.
    fn describe(&self) -> EngineInfo;

    /// Takes the next samples of the stream.
    ///
    /// # Errors
    ///
    /// When the engine fails: the replay stops with it.
    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Hypothesis>, EngineError>;

    /// The stream is over: returns the last hypotheses, all final, and
    /// starts a new stream for the next recording.
    ///
    /// # Errors
    ///
    /// When the engine fails: the replay stops with it.
    fn finish(&mut self) -> Result<Vec<Hypothesis>, EngineError>;
}

/// An engine's failure, in its own words.
#[derive(Debug, Clone, PartialEq, Eq, Hash, thiserror::Error)]
#[error("engine: {0}")]
pub struct EngineError(pub String);

/// What a report says about an engine.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    /// Short name of the engine (`fake`, `sherpa-onnx-online`…).
    pub name: String,
    /// The model and its variant, as its files name it.
    pub model: String,
    /// Version of the engine's library.
    pub version: String,
    /// Inference threads given to the engine.
    pub threads: u32,
}

/// Text recognized so far.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hypothesis {
    /// The text, as the engine writes it.
    pub text: String,
    /// Whether the utterance is over: its text will not change.
    pub is_final: bool,
    /// The language the engine says it heard, when it says one.
    pub lang: Option<Lang>,
}

/// A hypothesis, with when it came out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Emission {
    /// The hypothesis.
    pub hypothesis: Hypothesis,
    /// Seconds of the recording given to the engine when it came out.
    pub audio_position: f64,
    /// Seconds of the recording that had been spoken when it came out: its
    /// clock time since the replay started, times the replay speed. Equal
    /// to the clock time at 1×; `None` for an unpaced replay.
    pub audio_time: Option<f64>,
}

/// How fast the recording is given to the engine.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Pace {
    /// Each frame when it would have been fully heard, `speed` times faster
    /// than real time (1 for a microphone).
    Paced {
        /// Speed factor, above 0.
        speed: f64,
    },
    /// Every frame as soon as the engine takes it: for the real-time factor
    /// only, delays mean nothing.
    Unpaced,
}

/// The command-line switch that chooses a [`Pace`]: the speech recognizer's
/// `--unpaced` and the detector's `--paced` are the two opposite names of
/// the same choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pacing {
    /// Real time: each frame when a microphone would have given it.
    Real,
    /// As fast as the engine takes it: the real-time factor only.
    Fast,
}

impl Pacing {
    /// Reads `stt`'s `--unpaced`, a flag whose name says the fast replay.
    #[must_use]
    pub const fn from_unpaced(unpaced: bool) -> Self {
        if unpaced { Self::Fast } else { Self::Real }
    }

    /// Reads `vad`'s `--paced`, a flag whose name says the real-time
    /// replay.
    #[must_use]
    pub const fn from_paced(paced: bool) -> Self {
        if paced { Self::Real } else { Self::Fast }
    }

    /// The replay pace of this choice, the real-time one `speed` times
    /// faster than a microphone; a fast replay ignores `speed`, which the
    /// command line refuses beside `--unpaced`.
    #[must_use]
    pub const fn pace(self, speed: f64) -> Pace {
        match self {
            Self::Real => Pace::Paced { speed },
            Self::Fast => Pace::Unpaced,
        }
    }
}

/// What a replay gives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Replay {
    /// Length of the recording, in seconds.
    pub audio_seconds: f64,
    /// Clock time of the replay, waits included, in seconds.
    pub wall_seconds: f64,
    /// Clock time spent inside the engine's calls, in seconds.
    pub busy_seconds: f64,
    /// Every hypothesis, in the order they came out.
    pub emissions: Vec<Emission>,
}

impl Replay {
    /// Final hypotheses, in the order they came out.
    pub fn finals(&self) -> impl Iterator<Item = &Emission> {
        self.emissions.iter().filter(|e| e.hypothesis.is_final)
    }
}

/// A clock that moves only when told to: a replay against it measures
/// exactly what a fake engine simulates.
#[derive(Debug, Default)]
pub struct ManualClock {
    now: Mutex<Duration>,
}

impl ManualClock {
    /// A clock at zero.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves the clock forward, as a computation that takes `by`.
    pub fn advance(&self, by: Duration) {
        *self.now.lock() += by;
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Duration {
        *self.now.lock()
    }

    fn sleep_until(&self, deadline: Duration) {
        let mut now = self.now.lock();
        *now = (*now).max(deadline);
    }
}

/// Gives a recording to a recognizer in frames.
///
/// At a paced speed, the frame covering `[t, t + d]` of the recording is
/// given at `(t + d) / speed`: only once fully heard, as from a microphone.
/// Deadlines are counted from the start, so they never drift; an engine that
/// falls behind gets the next frames without waiting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Replayer {
    frame: Duration,
    pace: Pace,
}

/// Error of a replay.
#[derive(Debug, Clone, PartialEq, Eq, Hash, thiserror::Error)]
pub enum ReplayError {
    /// The engine failed.
    #[error(transparent)]
    Engine(#[from] EngineError),
    /// The settings cannot be replayed.
    #[error("{0}")]
    Settings(&'static str),
}

impl Replayer {
    /// A replayer in frames of `frame`, at `pace`.
    ///
    /// # Errors
    ///
    /// A frame shorter than one sample, or a speed that is not above 0.
    pub fn new(frame: Duration, pace: Pace) -> Result<Self, ReplayError> {
        if frame_samples(frame) == 0 {
            return Err(ReplayError::Settings("a frame holds at least one sample"));
        }
        if let Pace::Paced { speed } = pace
            && !(speed.is_finite() && speed > 0.0)
        {
            return Err(ReplayError::Settings("the speed is a number above 0"));
        }
        Ok(Self { frame, pace })
    }

    /// Replays `samples` into `recognizer`, then calls its `finish`.
    ///
    /// # Errors
    ///
    /// The first error of the engine.
    pub fn run(
        &self,
        samples: &[f32],
        recognizer: &mut dyn Recognizer,
        clock: &dyn Clock,
    ) -> Result<Replay, ReplayError> {
        let started = clock.now();
        let since_start = || clock.now().saturating_sub(started).as_secs_f64();
        let mut emissions = Vec::new();
        let mut busy = Duration::ZERO;
        // Times one call of the engine and keeps what it said, with the
        // audio it had then.
        let mut call = |result: Result<Vec<Hypothesis>, EngineError>,
                        before: Duration,
                        audio_position: f64|
         -> Result<(), ReplayError> {
            let hypotheses = result?;
            busy += clock.now().saturating_sub(before);
            let at = since_start();
            let audio_time = match self.pace {
                Pace::Paced { speed } => Some(at * speed),
                Pace::Unpaced => None,
            };
            emissions.extend(hypotheses.into_iter().map(|hypothesis| Emission {
                hypothesis,
                audio_position,
                audio_time,
            }));
            Ok(())
        };

        let frame_len = frame_samples(self.frame);
        for (index, frame) in samples.chunks(frame_len).enumerate() {
            let end = wav::seconds(index * frame_len + frame.len());
            if let Pace::Paced { speed } = self.pace {
                let deadline = Duration::try_from_secs_f64(end / speed)
                    .ok()
                    .and_then(|after| started.checked_add(after))
                    .ok_or(ReplayError::Settings(
                        "at this speed the replay lasts longer than the clock counts",
                    ))?;
                clock.sleep_until(deadline);
            }
            let before = clock.now();
            call(recognizer.accept(frame), before, end)?;
        }
        let audio_seconds = wav::seconds(samples.len());
        let before = clock.now();
        call(recognizer.finish(), before, audio_seconds)?;

        Ok(Replay {
            audio_seconds,
            wall_seconds: since_start(),
            busy_seconds: busy.as_secs_f64(),
            emissions,
        })
    }
}

fn frame_samples(frame: Duration) -> usize {
    usize::try_from(frame.as_micros() * u128::from(SAMPLE_RATE) / 1_000_000).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Counts what it gets, costs 5 ms per call on the manual clock.
    struct Counting<'a> {
        clock: &'a ManualClock,
        samples: usize,
        calls: Vec<Duration>,
    }

    impl Recognizer for Counting<'_> {
        fn describe(&self) -> EngineInfo {
            EngineInfo {
                name: "counting".into(),
                model: String::new(),
                version: String::new(),
                threads: 1,
            }
        }

        fn accept(&mut self, samples: &[f32]) -> Result<Vec<Hypothesis>, EngineError> {
            self.calls.push(self.clock.now());
            self.samples += samples.len();
            self.clock.advance(Duration::from_millis(5));
            Ok(Vec::new())
        }

        fn finish(&mut self) -> Result<Vec<Hypothesis>, EngineError> {
            Ok(vec![Hypothesis {
                text: "fin".into(),
                is_final: true,
                lang: None,
            }])
        }
    }

    #[test]
    fn paced_frames_come_when_fully_heard() {
        let clock = ManualClock::new();
        let mut engine = Counting {
            clock: &clock,
            samples: 0,
            calls: Vec::new(),
        };
        // 50 ms of audio in 20 ms frames, at 2×: frames end at 20, 40, 50 ms.
        let replayer =
            Replayer::new(Duration::from_millis(20), Pace::Paced { speed: 2.0 }).unwrap();
        let replay = replayer.run(&[0.0; 800], &mut engine, &clock).unwrap();
        assert_eq!(engine.samples, 800);
        let calls: Vec<_> = engine.calls.iter().map(Duration::as_millis).collect();
        assert_eq!(calls, [10, 20, 25]);
        assert!((replay.audio_seconds - 0.05).abs() < 1e-9);
        assert!((replay.busy_seconds - 0.015).abs() < 1e-9);
        assert!((replay.wall_seconds - 0.030).abs() < 1e-9);
        let last = &replay.emissions[0];
        assert!((last.audio_position - 0.05).abs() < 1e-9);
        assert!((last.audio_time.unwrap() - 0.060).abs() < 1e-9);
    }

    #[test]
    fn unpaced_replay_never_waits() {
        let clock = ManualClock::new();
        let mut engine = Counting {
            clock: &clock,
            samples: 0,
            calls: Vec::new(),
        };
        let replayer = Replayer::new(Duration::from_millis(20), Pace::Unpaced).unwrap();
        let replay = replayer.run(&[0.0; 3200], &mut engine, &clock).unwrap();
        assert!(
            (replay.wall_seconds - 0.05).abs() < 1e-9,
            "10 calls of 5 ms"
        );
        assert_eq!(replay.emissions[0].audio_time, None);
    }

    #[test]
    fn the_pacing_switches_ask_for_the_same_two_paces() {
        assert_eq!(Pacing::from_unpaced(true).pace(4.0), Pace::Unpaced);
        assert_eq!(
            Pacing::from_unpaced(false).pace(4.0),
            Pace::Paced { speed: 4.0 }
        );
        assert_eq!(Pacing::from_paced(false).pace(4.0), Pace::Unpaced);
        assert_eq!(
            Pacing::from_paced(true).pace(1.0),
            Pace::Paced { speed: 1.0 }
        );
    }

    #[test]
    fn refuses_settings_it_cannot_replay() {
        assert!(Replayer::new(Duration::ZERO, Pace::Unpaced).is_err());
        for speed in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(Replayer::new(Duration::from_millis(20), Pace::Paced { speed }).is_err());
        }
    }

    #[test]
    fn a_speed_too_slow_to_count_is_an_error_not_a_panic() {
        let clock = ManualClock::new();
        let mut engine = Counting {
            clock: &clock,
            samples: 0,
            calls: Vec::new(),
        };
        let replayer =
            Replayer::new(Duration::from_millis(20), Pace::Paced { speed: 1e-30 }).unwrap();
        let error = replayer.run(&[0.0; 320], &mut engine, &clock).unwrap_err();
        assert!(matches!(error, ReplayError::Settings(_)), "{error}");
    }

    #[test]
    fn the_system_clock_sleeps_until_the_deadline() {
        let clock = SystemClock::start();
        clock.sleep_until(Duration::from_millis(30));
        assert!(clock.now() >= Duration::from_millis(30));
    }
}
