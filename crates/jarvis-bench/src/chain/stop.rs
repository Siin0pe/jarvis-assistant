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

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use jarvis_protocol::{TurnId, VoiceEvent};
use jarvis_voice::clock::Clock;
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
    /// Where in the answer the stop fell.
    pub at: StopAt,
    /// From the call to `stop` to the end of the last non-zero sample
    /// rendered, in milliseconds; 0 when the stop cut no sound.
    pub silence_ms: f64,
    /// From the call to `stop` to `tts.ended`, in milliseconds.
    pub ended_ms: f64,
}

/// Where in an answer a stop fell, as the device saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StopAt {
    /// The device sounded after the call: the stop cut sound, and its
    /// silence is the delay of §6.1.
    Sound,
    /// A sentence was still being written into the device
    /// ([`PacedDevice::is_fed`]), but its buffer had run dry: a playback
    /// thread the system left asleep longer than the buffer lasts (or a
    /// voice computing its next part). Inside a sentence, yet the stop cut
    /// no sound, so its silence measures nothing.
    Starved,
    /// Between two sentences, or after the answer's end: nothing to cut.
    Gap,
}

impl StopAt {
    /// Whether the stop fell inside a sentence.
    #[must_use]
    pub fn in_sentence(self) -> bool {
        self != Self::Gap
    }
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
    clock: &Arc<dyn Clock>,
) -> Result<StopRun, StopError> {
    let device = PacedDevice::start(sample_rate, plan.device_buffer, Arc::clone(clock))?;
    let output = Box::new(device.output());
    run_stops(engine, &device, output, answers, settings, plan, clock)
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
    clock: &Arc<dyn Clock>,
) -> Result<StopRun, StopError> {
    if answers.is_empty() {
        return Err(StopError::NoAnswer);
    }
    // Unbounded: the queue sends two events per answer, at the pace of
    // speech, and its playback thread must never wait for the bench.
    let (events, heard) = mpsc::channel();
    let events_clock = Arc::clone(clock);
    let speaker = Speaker::start(engine, output, settings, Arc::clone(clock), move |event| {
        if events.send((event, events_clock.now())).is_err() {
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
        wait_for(
            &heard,
            &turn_id,
            Awaited::Started,
            trial,
            plan.timeout,
            clock.as_ref(),
        )?;
        // `tts.started` goes out just before the playback thread writes the
        // audio: on a loaded machine that thread can wait longer than the
        // stop's delay, and the stop then fell before any sound (macOS CI,
        // 0.35 s). The first sound is the device's.
        let first_sound =
            wait_for_sound(device, sounded_before, trial, plan.timeout, clock.as_ref())?;
        let after = stop_after(trial, plan.earliest, plan.latest);
        clock.sleep((first_sound + after).saturating_sub(clock.now()));
        let fed = device.is_fed();
        let stopped_at = clock.now();
        speaker.stop();
        let ended_at = wait_for(
            &heard,
            &turn_id,
            Awaited::Ended,
            trial,
            plan.timeout,
            clock.as_ref(),
        )?;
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
        let at = match (last_sound.is_some_and(|end| end > stopped_at), fed) {
            (true, _) => StopAt::Sound,
            (false, true) => StopAt::Starved,
            (false, false) => StopAt::Gap,
        };
        let silence = last_sound.map_or(Duration::ZERO, |end| end.saturating_sub(stopped_at));
        trials.push(StopTrial {
            after_first_sound_seconds: stopped_at.saturating_sub(first_sound).as_secs_f64(),
            at,
            silence_ms: silence.as_secs_f64() * 1_000.0,
            ended_ms: ended_at.saturating_sub(stopped_at).as_secs_f64() * 1_000.0,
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
/// turn. Polled every millisecond on `clock`: the device has no
/// notification, and a bench can spend a thread on it.
fn wait_for_sound(
    device: &PacedDevice,
    before: Option<Duration>,
    trial: usize,
    timeout: Duration,
    clock: &dyn Clock,
) -> Result<Duration, StopError> {
    let deadline = clock.now().saturating_add(timeout);
    loop {
        if device.last_sound() > before {
            return Ok(clock.now());
        }
        if clock.now() >= deadline {
            return Err(StopError::Timeout {
                trial,
                event: "device sound",
                timeout,
            });
        }
        clock.sleep(Duration::from_millis(1));
    }
}

/// Which event of a turn to wait for.
#[derive(Debug, Clone, Copy)]
enum Awaited {
    Started,
    Ended,
}

/// When `turn_id`'s `awaited` event came, on `clock`; other events are
/// skipped. Polled every millisecond, so a stepped clock can move it.
fn wait_for(
    heard: &Receiver<(VoiceEvent, Duration)>,
    turn_id: &TurnId,
    awaited: Awaited,
    trial: usize,
    timeout: Duration,
    clock: &dyn Clock,
) -> Result<Duration, StopError> {
    let deadline = clock.now().saturating_add(timeout);
    let matches = |event: &VoiceEvent| match (awaited, event) {
        (Awaited::Started, VoiceEvent::TtsStarted { turn_id: t })
        | (Awaited::Ended, VoiceEvent::TtsEnded { turn_id: t }) => t == turn_id,
        _ => false,
    };
    loop {
        match heard.try_recv() {
            Ok((event, at)) if matches(&event) => return Ok(at),
            // Another event, or none yet.
            Ok(_) | Err(TryRecvError::Empty) => {}
            // The queue's playback thread ended: no event will come.
            Err(TryRecvError::Disconnected) => {
                return Err(StopError::Speaker(SpeakerError::Stopped));
            }
        }
        if clock.now() >= deadline {
            return Err(StopError::Timeout {
                trial,
                event: match awaited {
                    Awaited::Started => "tts.started",
                    Awaited::Ended => "tts.ended",
                },
                timeout,
            });
        }
        clock.sleep(Duration::from_millis(1));
    }
}

#[cfg(test)]
mod tests;
