//! The engine and the output of the speech bench, instrumented: each
//! synthesis is timed, and the output plays for as long as its audio lasts,
//! as a loudspeaker does.

use std::sync::Arc;
use std::time::{Duration, Instant};

use jarvis_protocol::Lang;
use jarvis_voice::{AudioOutput, OutputError, Speech, TtsEngine, TtsError};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

/// One synthesis, as the queue asked for it: two short sentences joined
/// count as one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentenceTiming {
    /// Characters of the text synthesized.
    pub chars: usize,
    /// Time inside the engine, in seconds.
    pub synthesis_seconds: f64,
    /// Length of the speech it gave, in seconds.
    pub audio_seconds: f64,
}

/// What the timed engine and the output saw of the current answer.
#[derive(Debug, Default)]
pub(crate) struct Log {
    pub(crate) syntheses: Vec<SentenceTiming>,
    pub(crate) failure: Option<TtsError>,
    /// When each sentence's first sample went to the output, and when its
    /// last did.
    pub(crate) plays: Vec<(Instant, Instant)>,
    pub(crate) heard: Vec<Speech>,
}

pub(crate) type SharedLog = Arc<Mutex<Log>>;

/// The engine under test, timed.
pub(crate) struct Timed {
    pub(crate) inner: Box<dyn TtsEngine>,
    pub(crate) log: SharedLog,
}

impl TtsEngine for Timed {
    fn synthesize(&mut self, text: &str, lang: Lang) -> Result<Speech, TtsError> {
        let started = Instant::now();
        let speech = self.inner.synthesize(text, lang);
        let synthesis_seconds = started.elapsed().as_secs_f64();
        let mut log = self.log.lock();
        match &speech {
            Ok(speech) => log.syntheses.push(SentenceTiming {
                chars: text.chars().count(),
                synthesis_seconds,
                audio_seconds: seconds_of(speech),
            }),
            Err(error) => {
                log.failure.get_or_insert_with(|| error.clone());
            }
        }
        speech
    }
}

/// A loudspeaker without a device: takes as long as the speech lasts.
pub(crate) struct RealTime {
    pub(crate) log: SharedLog,
}

impl AudioOutput for RealTime {
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        let started = Instant::now();
        let deadline = started + Duration::from_secs_f64(seconds_of(speech));
        // Checks `stop` every 10 ms of audio, as the port asks.
        loop {
            let now = Instant::now();
            if now >= deadline || stop.is_cancelled() {
                break;
            }
            std::thread::sleep((deadline - now).min(Duration::from_millis(10)));
        }
        let ended = Instant::now();
        let mut log = self.log.lock();
        log.plays.push((started, ended));
        log.heard.push(speech.clone());
        Ok(())
    }
}

/// Length of `speech`, in seconds.
#[allow(
    clippy::cast_precision_loss,
    reason = "sample counts stay far below 2^52"
)]
pub(crate) fn seconds_of(speech: &Speech) -> f64 {
    if speech.sample_rate == 0 {
        return 0.0;
    }
    speech.samples.len() as f64 / f64::from(speech.sample_rate)
}
