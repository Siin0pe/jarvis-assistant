//! The voice stop (§6.1: speech stops within 100 ms of `tts.stop()` or a
//! barge-in): answers go through the real sentence queue
//! ([`jarvis_voice::Speaker`]) to a [`PacedDevice`], and
//! [`Speaker::stop`](jarvis_voice::Speaker::stop) is called while they
//! sound. The delay is from the call to the end of the last non-zero sample
//! the device rendered.
//!
//! A barge-in reaches the voice as the same `stop` (the orchestrator calls
//! `tts.stop()` on `voice.speech_start` while Jarvis speaks), so one measure
//! covers both.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use jarvis_protocol::{TurnId, VoiceEvent};
use jarvis_voice::{AudioOutput, Speaker, SpeakerError, SpeakerSettings, TtsEngine};
use serde::{Deserialize, Serialize};

use super::device::{DeviceError, PacedDevice};
use crate::tts::answers::Answer;

/// How the stops are spread.
#[derive(Debug, Clone, PartialEq)]
pub struct StopPlan {
    /// Stops measured.
    pub trials: usize,
    /// Earliest stop after the answer's first sound.
    pub earliest: Duration,
    /// Latest stop after the answer's first sound.
    pub latest: Duration,
    /// Buffer between the output and the device.
    pub device_buffer: Duration,
    /// How long an answer may take to start sounding, or to end once
    /// stopped.
    pub timeout: Duration,
}

/// One stop.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StopTrial {
    /// When the stop came after the answer's first sound, in seconds.
    pub after_first_sound_seconds: f64,
    /// Whether a sentence was still sounding when `stop` was called: the
    /// device sounded after the call, or a sentence was still being written
    /// into it ([`PacedDevice::is_fed`]: a playback thread the system left
    /// waiting longer than the device's buffer lets it run dry, and the
    /// device is silent for a moment inside the sentence). False when the
    /// stop fell in a gap between two sentences (or after the answer's
    /// end), where there was nothing to cut.
    pub sounding: bool,
    /// From the call to `stop` to the end of the last non-zero sample
    /// rendered, in milliseconds; 0 when nothing was sounding.
    pub silence_ms: f64,
    /// From the call to `stop` to `tts.ended`, in milliseconds.
    pub ended_ms: f64,
}

/// The stops of a run.
#[derive(Debug, Clone, PartialEq)]
pub struct StopRun {
    /// Every stop, in order.
    pub trials: Vec<StopTrial>,
    /// Device periods lost because its thread woke too late.
    pub underruns: u64,
}

/// Why the measure failed.
#[derive(Debug, thiserror::Error)]
pub enum StopError {
    /// The device did not start.
    #[error("device")]
    Device(#[from] DeviceError),
    /// The queue did not start or stopped.
    #[error("speech queue")]
    Speaker(#[from] SpeakerError),
    /// No answer to speak.
    #[error("no answer to speak")]
    NoAnswer,
    /// An answer did not start sounding, or did not end once stopped, in
    /// time.
    #[error("trial {trial}: no {event} within {timeout:?}")]
    Timeout {
        /// The trial, counted from 0.
        trial: usize,
        /// The event waited for.
        event: &'static str,
        /// How long the bench waited.
        timeout: Duration,
    },
}

/// Speaks `answers` in turn with `engine`, at `sample_rate`, and stops each
/// one while it sounds, as `plan` says.
///
/// # Errors
///
/// A [`StopError`] when the device or the queue fails, or an answer does
/// not start or end in time.
pub fn measure_stops(
    engine: Box<dyn TtsEngine>,
    sample_rate: u32,
    answers: &[Answer],
    settings: &SpeakerSettings,
    plan: &StopPlan,
) -> Result<StopRun, StopError> {
    let device = PacedDevice::start(sample_rate, plan.device_buffer)?;
    let output = Box::new(device.output());
    run_stops(engine, &device, output, answers, settings, plan)
}

/// [`measure_stops`] on `device`, played through `output`: a test puts a
/// slow output between the queue and the device.
fn run_stops(
    engine: Box<dyn TtsEngine>,
    device: &PacedDevice,
    output: Box<dyn AudioOutput>,
    answers: &[Answer],
    settings: &SpeakerSettings,
    plan: &StopPlan,
) -> Result<StopRun, StopError> {
    if answers.is_empty() {
        return Err(StopError::NoAnswer);
    }
    // Unbounded: the queue sends two events per answer, at the pace of
    // speech, and its playback thread must never wait for the bench.
    let (events, heard) = mpsc::channel();
    let speaker = Speaker::start(engine, output, settings, move |event| {
        if events.send((event, Instant::now())).is_err() {
            tracing::debug!("the bench stopped listening");
        }
    })?;
    let mut trials = Vec::with_capacity(plan.trials);
    for (trial, answer) in answers.iter().cycle().take(plan.trials).enumerate() {
        let turn_id = TurnId::new(format!("stop-{trial}"));
        let sounded_before = device.last_sound();
        for sentence in &answer.sentences {
            speaker.speak(sentence.clone(), turn_id.clone(), answer.lang)?;
        }
        wait_for(&heard, &turn_id, Awaited::Started, trial, plan.timeout)?;
        // `tts.started` goes out just before the playback thread writes the
        // audio: on a loaded machine that thread can wait longer than the
        // stop's delay, and the stop then fell before any sound (macOS CI,
        // 0.35 s). The first sound is the device's.
        let first_sound = wait_for_sound(device, sounded_before, trial, plan.timeout)?;
        let after = stop_after(trial, plan.earliest, plan.latest);
        std::thread::sleep((first_sound + after).saturating_duration_since(Instant::now()));
        let fed = device.is_fed();
        let stopped_at = Instant::now();
        speaker.stop();
        let ended_at = wait_for(&heard, &turn_id, Awaited::Ended, trial, plan.timeout)?;
        // What is left in the device's buffer plays out: wait until the
        // device has played it, never for a fixed time, which a render
        // thread left asleep on a loaded machine outlasts.
        if !device.wait_played(plan.timeout) {
            return Err(StopError::Timeout {
                trial,
                event: "device played out",
                timeout: plan.timeout,
            });
        }
        let last_sound = device.last_sound();
        speaker.end_turn(turn_id)?;
        let sounding = fed || last_sound.is_some_and(|end| end > stopped_at);
        let silence = last_sound.map_or(Duration::ZERO, |end| {
            end.saturating_duration_since(stopped_at)
        });
        trials.push(StopTrial {
            after_first_sound_seconds: (stopped_at - first_sound).as_secs_f64(),
            sounding,
            silence_ms: silence.as_secs_f64() * 1_000.0,
            ended_ms: ended_at.saturating_duration_since(stopped_at).as_secs_f64() * 1_000.0,
        });
    }
    speaker.shutdown();
    Ok(StopRun {
        trials,
        underruns: device.underruns(),
    })
}

/// The `trial`th stop's time after the first sound: spread evenly over
/// `[earliest, latest]` by the golden ratio, so any number of trials covers
/// the range, and a run gives the same times as the last.
fn stop_after(trial: usize, earliest: Duration, latest: Duration) -> Duration {
    const GOLDEN: f64 = 0.618_033_988_749_895;
    #[expect(clippy::cast_precision_loss, reason = "trial counts stay small")]
    let fraction = (trial as f64 * GOLDEN).fract();
    earliest + latest.saturating_sub(earliest).mul_f64(fraction)
}

/// When `device` first sounded after `before`, its last sound before this
/// turn. Polled every millisecond: the device has no notification, and a
/// bench can spend a thread on it.
fn wait_for_sound(
    device: &PacedDevice,
    before: Option<Instant>,
    trial: usize,
    timeout: Duration,
) -> Result<Instant, StopError> {
    let deadline = Instant::now() + timeout;
    loop {
        if device.last_sound() > before {
            return Ok(Instant::now());
        }
        if Instant::now() >= deadline {
            return Err(StopError::Timeout {
                trial,
                event: "device sound",
                timeout,
            });
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Which event of a turn to wait for.
#[derive(Debug, Clone, Copy)]
enum Awaited {
    Started,
    Ended,
}

/// When `turn_id`'s `awaited` event came; other events are skipped.
fn wait_for(
    heard: &Receiver<(VoiceEvent, Instant)>,
    turn_id: &TurnId,
    awaited: Awaited,
    trial: usize,
    timeout: Duration,
) -> Result<Instant, StopError> {
    let deadline = Instant::now() + timeout;
    let matches = |event: &VoiceEvent| match (awaited, event) {
        (Awaited::Started, VoiceEvent::TtsStarted { turn_id: t })
        | (Awaited::Ended, VoiceEvent::TtsEnded { turn_id: t }) => t == turn_id,
        _ => false,
    };
    loop {
        match heard.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok((event, at)) if matches(&event) => return Ok(at),
            Ok(_) => {}
            // The queue's playback thread ended: no event will come.
            Err(RecvTimeoutError::Disconnected) => {
                return Err(StopError::Speaker(SpeakerError::Stopped));
            }
            Err(RecvTimeoutError::Timeout) => {
                return Err(StopError::Timeout {
                    trial,
                    event: match awaited {
                        Awaited::Started => "tts.started",
                        Awaited::Ended => "tts.ended",
                    },
                    timeout,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::Lang;

    use super::*;
    use crate::tts::fake::{FAKE_SAMPLE_RATE, FakeVoice};

    /// 0.1 s of sound per character, after `cost`.
    fn tone(cost: Duration) -> Box<dyn TtsEngine> {
        Box::new(FakeVoice::new(cost, Duration::ZERO, Duration::from_millis(100)).with_level(0.25))
    }

    fn plan(trials: usize) -> StopPlan {
        StopPlan {
            trials,
            earliest: Duration::from_millis(200),
            latest: Duration::from_millis(600),
            device_buffer: Duration::from_millis(20),
            timeout: Duration::from_secs(5),
        }
    }

    fn answer(sentences: &[&str]) -> Answer {
        Answer {
            lang: Lang::Fr,
            sentences: sentences.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    #[test]
    fn a_stop_silences_the_device_within_its_buffer() {
        // Each sentence lasts 2 s: every stop falls in sound.
        let answers = [answer(&["Vingt caractères ici.", "Et vingt de plus, là."])];
        let settings = SpeakerSettings {
            min_sentence_chars: 0,
        };
        let engine = tone(Duration::from_millis(5));
        let trials = measure_stops(engine, FAKE_SAMPLE_RATE, &answers, &settings, &plan(3))
            .unwrap()
            .trials;
        assert_eq!(trials.len(), 3);
        for trial in &trials {
            assert!(trial.sounding, "{trial:?}");
            // Without the stop the sound would go on for more than 1.4 s;
            // with it, about 35 ms (buffer, a look, a period), 178 ms on a
            // loaded macOS runner: the limit sits far from both.
            assert!(trial.silence_ms < 700.0, "{trial:?}");
            assert!(trial.ended_ms < 700.0, "{trial:?}");
            // Planned between 0.2 and 0.6 s; a late sleep only adds.
            assert!(
                (0.19..1.5).contains(&trial.after_first_sound_seconds),
                "{trial:?}"
            );
        }
    }

    /// An output whose first sentence reaches the device late, as when the
    /// system leaves the playback thread waiting after `tts.started`.
    struct LateOutput {
        inner: Box<dyn AudioOutput>,
        late: Option<Duration>,
    }

    impl AudioOutput for LateOutput {
        fn play(
            &mut self,
            speech: &jarvis_voice::Speech,
            stop: &tokio_util::sync::CancellationToken,
        ) -> Result<(), jarvis_voice::OutputError> {
            if let Some(late) = self.late.take() {
                std::thread::sleep(late);
            }
            self.inner.play(speech, stop)
        }
    }

    #[test]
    fn a_playback_thread_late_after_tts_started_still_stops_in_sound() {
        // The first sentence reaches the device 500 ms after `tts.started`,
        // past the stop's 200 ms: timed from `tts.started`, the stop fell
        // before any sound (macOS CI). Timed from the device, it falls in.
        let answers = [answer(&["Vingt caractères ici."])];
        let settings = SpeakerSettings {
            min_sentence_chars: 0,
        };
        let mut plan = plan(1);
        plan.latest = plan.earliest;
        let device = PacedDevice::start(FAKE_SAMPLE_RATE, plan.device_buffer).unwrap();
        let output = Box::new(LateOutput {
            inner: Box::new(device.output()),
            late: Some(Duration::from_millis(500)),
        });
        let engine = tone(Duration::from_millis(5));
        let trials = run_stops(engine, &device, output, &answers, &settings, &plan)
            .unwrap()
            .trials;
        assert!(trials[0].sounding, "{:?}", trials[0]);
        assert!(trials[0].silence_ms < 700.0, "{:?}", trials[0]);
    }

    #[test]
    fn a_stop_while_the_device_starves_mid_sentence_is_in_sound() {
        // The playback thread writes 0.2 s of a 2.1 s sentence, then sleeps
        // 0.6 s between two looks: the 20 ms buffer runs dry and the device
        // is silent from about 0.2 s. The stop falls at 0.45 s, 0.25 s
        // from the start of the stall and 0.35 s from its end, inside a
        // sentence still under way. Read from the
        // device's sound alone, it fell in a gap (macOS CI, three times:
        // stops 0.21 to 0.36 s into a sentence, `sounding: false`).
        let answers = [answer(&["Vingt caractères ici."])];
        let settings = SpeakerSettings {
            min_sentence_chars: 0,
        };
        let mut plan = plan(1);
        plan.earliest = Duration::from_millis(450);
        plan.latest = plan.earliest;
        let device = PacedDevice::start(FAKE_SAMPLE_RATE, plan.device_buffer).unwrap();
        let output = Box::new(
            device
                .output()
                .waking_late(Duration::from_millis(200), Duration::from_millis(600)),
        );
        let engine = tone(Duration::from_millis(5));
        let trials = run_stops(engine, &device, output, &answers, &settings, &plan)
            .unwrap()
            .trials;
        assert!(trials[0].sounding, "{:?}", trials[0]);
        // Once the playback thread wakes, it sees the stop and writes
        // nothing more: without the stop, 1.9 s of the sentence would
        // still sound after its stall.
        assert!(trials[0].silence_ms < 700.0, "{:?}", trials[0]);
    }

    #[test]
    fn the_sound_left_in_the_buffer_counts_even_when_the_device_plays_it_late() {
        // The render thread sleeps 0.6 s from about 0.3 s (once 0.3 s of
        // the sentence is written, 20 ms ahead of it), so the 20 ms left in
        // the buffer at the stop (0.45 s) plays from about 0.9 s, past the
        // 220 ms the measure once slept after `tts.ended`: read then, the
        // device's last sound was before the stop and the silence 0.
        let answers = [answer(&["Vingt caractères ici."])];
        let settings = SpeakerSettings {
            min_sentence_chars: 0,
        };
        let mut plan = plan(1);
        plan.earliest = Duration::from_millis(450);
        plan.latest = plan.earliest;
        let device = PacedDevice::start(FAKE_SAMPLE_RATE, plan.device_buffer).unwrap();
        let output = Box::new(
            device
                .output()
                .rendering_late(Duration::from_millis(300), Duration::from_millis(600)),
        );
        let engine = tone(Duration::from_millis(5));
        let trial = run_stops(engine, &device, output, &answers, &settings, &plan)
            .unwrap()
            .trials[0];
        assert!(trial.sounding, "{trial:?}");
        // The buffer's sound ends at least 0.4 s after the stop: from 0.45
        // s to the render thread's wake at 0.9 s, at the earliest.
        assert!(trial.silence_ms >= 400.0, "{trial:?}");
    }

    #[test]
    fn a_stop_in_a_gap_is_not_counted_as_sounding() {
        // One character (0.1 s) per sentence, the next one 1.5 s later:
        // the gap runs from 0.1 to 1.5 s, and the stop falls at 0.8 s,
        // 0.7 s from both ends. A loaded macOS runner plays the paced
        // device up to three times slower than real time, and a stop
        // 100 to 150 ms after the first sentence was still counted as
        // sounding (JAR-123's CI).
        let answers = [answer(&["a", "b"])];
        let settings = SpeakerSettings {
            min_sentence_chars: 0,
        };
        let engine = tone(Duration::from_millis(1_500));
        let mut plan = plan(1);
        plan.earliest = Duration::from_millis(800);
        plan.latest = plan.earliest;
        let trials = measure_stops(engine, FAKE_SAMPLE_RATE, &answers, &settings, &plan)
            .unwrap()
            .trials;
        assert!(!trials[0].sounding, "{:?}", trials[0]);
        assert!(trials[0].silence_ms.abs() < f64::EPSILON);
    }

    #[test]
    fn stops_spread_over_the_range() {
        let (earliest, latest) = (Duration::from_millis(300), Duration::from_secs(3));
        let times: Vec<Duration> = (0..20).map(|t| stop_after(t, earliest, latest)).collect();
        assert_eq!(times[0], earliest);
        assert!(times.iter().all(|t| (earliest..latest).contains(t)));
        // Every tenth of the range holds at least one stop.
        let range = latest.saturating_sub(earliest);
        for tenth in 0..10 {
            let low = earliest + range * tenth / 10;
            let high = earliest + range * (tenth + 1) / 10;
            assert!(times.iter().any(|t| (low..high).contains(t)), "{tenth}");
        }
    }
}
