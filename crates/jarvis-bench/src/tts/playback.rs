//! The engine and the output of the speech bench, instrumented: each
//! synthesis is timed, and the output plays for as long as its audio lasts,
//! as a loudspeaker does.

use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use jarvis_protocol::{Lang, TurnId};
use jarvis_voice::{AudioOutput, OutputError, Speech, TtsEngine, TtsError};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use jarvis_voice::clock::Clock;

/// One synthesis, as the queue asked for it.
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
    /// When each sentence's first sample went to the output, and when its
    /// last did, on the clock the bench gave the output.
    pub(crate) plays: Vec<(Duration, Duration)>,
    /// The speech heard, kept only when [`Log::keep_speech`] is set.
    pub(crate) heard: Vec<Speech>,
    /// Whether the output keeps a copy of what it plays.
    pub(crate) keep_speech: bool,
}

/// What tells the bench an answer is over: its end, or the reason it will
/// never come. The queue sends `tts.ended` only for a turn that started to
/// sound, so a failed or silent sentence must say so itself.
#[derive(Debug)]
pub(crate) enum Heard {
    /// `tts.ended` of a turn.
    Ended(TurnId),
    /// The engine failed on a sentence.
    Failed(TtsError),
    /// The engine gave a sentence no audio.
    Silent,
}

pub(crate) type SharedLog = Arc<Mutex<Log>>;

/// The engine under test, timed.
pub(crate) struct Timed {
    pub(crate) inner: Box<dyn TtsEngine>,
    pub(crate) log: SharedLog,
    pub(crate) heard: mpsc::Sender<Heard>,
    /// The clock its synthesis time is measured on: the system's in the
    /// bench, a stepped one in a test.
    pub(crate) clock: Arc<dyn Clock>,
}

impl TtsEngine for Timed {
    fn synthesize(&mut self, text: &str, lang: Lang) -> Result<Speech, TtsError> {
        let started = self.clock.now();
        let speech = self.inner.synthesize(text, lang);
        let synthesis_seconds = self.clock.now().saturating_sub(started).as_secs_f64();
        let news = match &speech {
            Ok(speech) => {
                self.log.lock().syntheses.push(SentenceTiming {
                    chars: text.chars().count(),
                    synthesis_seconds,
                    audio_seconds: seconds_of(speech),
                });
                speech.samples.is_empty().then_some(Heard::Silent)
            }
            Err(error) => Some(Heard::Failed(error.clone())),
        };
        if let Some(news) = news
            && self.heard.send(news).is_err()
        {
            tracing::debug!("the bench stopped listening");
        }
        speech
    }
}

/// A loudspeaker without a device: takes as long as the speech lasts, on
/// the clock it is given.
pub(crate) struct RealTime {
    log: SharedLog,
    clock: Arc<dyn Clock>,
}

impl RealTime {
    /// An output that paces and timestamps its playbacks on `clock`: the
    /// system's clock in the bench, a stepped one in the test that makes a
    /// playback exact.
    pub(crate) fn with_clock(log: SharedLog, clock: Arc<dyn Clock>) -> Self {
        Self { log, clock }
    }
}

impl AudioOutput for RealTime {
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        let started = self.clock.now();
        let deadline = started.saturating_add(Duration::from_secs_f64(seconds_of(speech)));
        // Checks `stop` every 10 ms of audio, as the port asks.
        loop {
            let now = self.clock.now();
            if now >= deadline || stop.is_cancelled() {
                break;
            }
            self.clock
                .sleep_until((now + Duration::from_millis(10)).min(deadline));
        }
        let ended = self.clock.now();
        // The copy, if any, is made outside the lock.
        let copy = self.log.lock().keep_speech.then(|| speech.clone());
        let mut log = self.log.lock();
        log.plays.push((started, ended));
        log.heard.extend(copy);
        Ok(())
    }
}

/// Length of `speech`, in seconds.
#[expect(
    clippy::cast_precision_loss,
    reason = "sample counts stay far below 2^52"
)]
pub(crate) fn seconds_of(speech: &Speech) -> f64 {
    if speech.sample_rate == 0 {
        return 0.0;
    }
    speech.samples.len() as f64 / f64::from(speech.sample_rate)
}

#[cfg(test)]
mod tests {
    use super::{
        Arc, AudioOutput, CancellationToken, Clock, Duration, Mutex, RealTime, SharedLog, Speech,
        mpsc,
    };
    use jarvis_voice::clock::SteppedClock;

    /// `seconds` of a constant level at 16 kHz.
    fn tone(seconds: f64) -> Speech {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a few seconds of samples"
        )]
        let len = (seconds * 16_000.0) as usize;
        Speech {
            samples: vec![0.25; len],
            sample_rate: 16_000,
        }
    }

    #[test]
    fn a_playback_lasts_exactly_its_audio_on_a_stepped_clock() {
        const STEP: Duration = Duration::from_millis(10);

        let clock = Arc::new(SteppedClock::new());
        let log = SharedLog::default();
        let output_clock: Arc<dyn Clock> = clock.clone();
        let mut output = RealTime::with_clock(Arc::clone(&log), output_clock);
        let stop = CancellationToken::new();
        let ended = Arc::new(Mutex::new(None));
        let (started, from_worker) = mpsc::channel();
        let worker_clock = Arc::clone(&clock);
        let worker_ended = Arc::clone(&ended);
        let playback = std::thread::spawn(move || {
            // The guard registers the thread; the test steps it until the
            // playback ends.
            let _worker = worker_clock.worker();
            started
                .send(())
                .expect("the test still drives the stepped clock");
            output.play(&tone(0.5), &stop).expect("the output plays");
            *worker_ended.lock() = Some(worker_clock.now());
        });
        // The worker is registered and about to play: no time has passed.
        from_worker.recv().expect("the playback thread started");
        clock.advance(Duration::ZERO);
        let mut elapsed = Duration::ZERO;
        while ended.lock().is_none() {
            assert!(
                elapsed < Duration::from_secs(5),
                "the playback did not end after {elapsed:?} of stepped time"
            );
            clock.advance(STEP);
            elapsed += STEP;
        }
        playback.join().expect("the playback thread");
        // Not about 0.5 s of wall time: exactly half a second of the
        // clock, whatever the machine's load.
        assert_eq!(*ended.lock(), Some(Duration::from_millis(500)));
        let plays = log.lock().plays.clone();
        assert_eq!(plays, vec![(Duration::ZERO, Duration::from_millis(500))]);
    }
}
