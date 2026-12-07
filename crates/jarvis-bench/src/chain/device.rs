//! A loudspeaker without a device: an [`AudioOutput`] that writes into a
//! small buffer, which a thread renders one period at a time at the pace of
//! a sound card. It notes when the last non-zero sample was rendered: the
//! end of what a listener hears.
//!
//! ```text
//! Speaker ─► DeviceOutput::play ─► buffer (device_buffer) ─► render thread
//!            (checks `stop`)                                 (one period every
//!                                                             period, notes the
//!                                                             last sound)
//! ```
//!
//! On a stop, `play` returns and writes nothing more; what is already in
//! the buffer still plays, as it would on a device whose buffer is not
//! flushed. The silence after `tts.stop()` thus counts the queue's reaction
//! and the buffer's length.
//!
//! A bench reads the device, not its own clock: whether a speech is still
//! being written into it ([`PacedDevice::is_fed`]), even while a late
//! writer lets the buffer run dry, and when it has played everything
//! written ([`PacedDevice::wait_played`]), however late its render thread.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use jarvis_voice::{AudioOutput, OutputError, Speech};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use super::microphone::{CALLBACK_PERIOD, frames_in_callback};

/// State shared by the output and the render thread.
#[derive(Debug)]
struct Shared {
    /// Samples written and not rendered yet; at most `capacity`.
    buffer: Mutex<VecDeque<f32>>,
    capacity: usize,
    /// When the render thread started: the origin of `last_sound_ns`.
    origin: Instant,
    /// End of the last non-zero sample rendered, in nanoseconds after
    /// `origin`; 0 before any.
    last_sound_ns: AtomicU64,
    /// Periods the render thread was too late to render.
    underruns: AtomicU64,
    /// Whether an output is writing a speech into the buffer.
    fed: AtomicBool,
    /// Periods rendered, counted once `last_sound_ns` holds what each
    /// played.
    rendered: AtomicU64,
    /// How long the render thread sleeps before its next period, once: the
    /// system leaving it asleep. Nanoseconds; 0 for none.
    #[cfg(test)]
    late_render_ns: AtomicU64,
    /// Ends the render thread.
    closed: AtomicBool,
}

/// A paced device that renders at `sample_rate`.
#[derive(Debug)]
pub struct PacedDevice {
    shared: Arc<Shared>,
    sample_rate: u32,
    thread: Option<JoinHandle<()>>,
}

/// Why the device could not start.
#[derive(Debug, thiserror::Error)]
pub enum DeviceError {
    /// The rate or the buffer gives a period or a buffer of no sample.
    #[error("{0}")]
    Settings(String),
    /// The render thread did not start.
    #[error("cannot start the render thread")]
    Spawn(#[source] std::io::Error),
}

impl PacedDevice {
    /// Starts rendering at `sample_rate`, one [`CALLBACK_PERIOD`] at a
    /// time, with a buffer of `buffer` between the output and the device.
    ///
    /// # Errors
    ///
    /// [`DeviceError::Settings`] when the period or the buffer holds no
    /// sample, [`DeviceError::Spawn`] when the thread cannot start.
    pub fn start(sample_rate: u32, buffer: Duration) -> Result<Self, DeviceError> {
        let period = frames_in_callback(0, sample_rate);
        let capacity = samples_in(buffer, sample_rate);
        if period == 0 || capacity == 0 {
            return Err(DeviceError::Settings(format!(
                "a period of {period} and a buffer of {capacity} samples at {sample_rate} Hz"
            )));
        }
        let shared = Arc::new(Shared {
            buffer: Mutex::new(VecDeque::with_capacity(capacity)),
            capacity,
            origin: Instant::now(),
            last_sound_ns: AtomicU64::new(0),
            underruns: AtomicU64::new(0),
            fed: AtomicBool::new(false),
            rendered: AtomicU64::new(0),
            #[cfg(test)]
            late_render_ns: AtomicU64::new(0),
            closed: AtomicBool::new(false),
        });
        let render = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("bench-device".to_owned())
            .spawn(move || render_loop(&render, sample_rate))
            .map_err(DeviceError::Spawn)?;
        Ok(Self {
            shared,
            sample_rate,
            thread: Some(thread),
        })
    }

    /// An output that writes into this device.
    #[must_use]
    pub fn output(&self) -> DeviceOutput {
        DeviceOutput {
            shared: Arc::clone(&self.shared),
            sample_rate: self.sample_rate,
            #[cfg(test)]
            late: None,
        }
    }

    /// Periods lost because the render thread woke too late.
    #[must_use]
    pub fn underruns(&self) -> u64 {
        self.shared.underruns.load(Ordering::Relaxed)
    }

    /// Whether an output is still writing a speech into the device: true
    /// from the start of [`DeviceOutput::play`] to its return. Its buffer
    /// may have run dry meanwhile, when the system left the writing thread
    /// waiting longer than the buffer lasts: the speech is still under way,
    /// starved, not over.
    #[must_use]
    pub fn is_fed(&self) -> bool {
        self.shared.fed.load(Ordering::Acquire)
    }

    /// Waits until the device has played everything written into it:
    /// its buffer is empty and a period was rendered since, so
    /// [`last_sound`](Self::last_sound) is final. Polled every millisecond,
    /// for a bench. Call it once nothing writes any more.
    ///
    /// Returns false when `timeout` passed first.
    #[must_use]
    pub fn wait_played(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut emptied = None;
        while Instant::now() < deadline {
            let rendered = self.shared.rendered.load(Ordering::Acquire);
            match emptied {
                Some(at) if rendered > at => return true,
                Some(_) => {}
                None if self.shared.buffer.lock().is_empty() => emptied = Some(rendered),
                None => {}
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        false
    }

    /// When the last non-zero sample ended, if any sounded yet.
    #[must_use]
    pub fn last_sound(&self) -> Option<Instant> {
        match self.shared.last_sound_ns.load(Ordering::Acquire) {
            0 => None,
            ns => Some(self.shared.origin + Duration::from_nanos(ns)),
        }
    }
}

impl Drop for PacedDevice {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!("the render thread panicked");
        }
    }
}

/// Renders one period every period, from absolute deadlines. A period
/// whose time passed while the thread was late is lost, as a sound card
/// underruns: the thread never renders two periods at once, so the buffer
/// never drains faster than the device's clock.
fn render_loop(shared: &Shared, sample_rate: u32) {
    let start = Instant::now();
    let scheduled = |index: u64| start + CALLBACK_PERIOD * u32::try_from(index).unwrap_or(u32::MAX);
    let mut index = 0_u64;
    while !shared.closed.load(Ordering::Acquire) {
        #[cfg(test)]
        match shared.late_render_ns.swap(0, Ordering::AcqRel) {
            0 => {}
            ns => std::thread::sleep(Duration::from_nanos(ns)),
        }
        let now = Instant::now();
        // Late by whole periods: those were played as silence.
        let behind = now.saturating_duration_since(scheduled(index)).as_micros()
            / CALLBACK_PERIOD.as_micros();
        if behind > 0 {
            let behind = u64::try_from(behind).unwrap_or(u64::MAX);
            shared.underruns.fetch_add(behind, Ordering::Relaxed);
            index += behind;
        }
        // The period plays from now, one sample after another.
        let plays_from = now.max(scheduled(index));
        let period = frames_in_callback(index, sample_rate);
        let last = {
            let mut buffer = shared.buffer.lock();
            let take = period.min(buffer.len());
            // The index after the last non-zero sample of the period.
            let last = buffer
                .iter()
                .take(take)
                .rposition(|sample| *sample != 0.0)
                .map(|index| index + 1);
            buffer.drain(..take);
            last
        };
        if let Some(end) = last {
            let sound_end = plays_from + duration_of(end, sample_rate);
            let ns = u64::try_from(sound_end.duration_since(shared.origin).as_nanos())
                .unwrap_or(u64::MAX)
                .max(1);
            shared.last_sound_ns.store(ns, Ordering::Release);
        }
        shared.rendered.fetch_add(1, Ordering::Release);
        index += 1;
        std::thread::sleep(scheduled(index).saturating_duration_since(Instant::now()));
    }
}

/// Writes into a [`PacedDevice`]'s buffer.
#[derive(Debug)]
pub struct DeviceOutput {
    shared: Arc<Shared>,
    sample_rate: u32,
    /// A thread the system leaves asleep once some speech is written.
    #[cfg(test)]
    late: Option<Late>,
}

/// Once `after` samples of a speech are written, `thread` sleeps
/// `duration` more than it meant to, once.
#[cfg(test)]
#[derive(Debug, Clone, Copy)]
struct Late {
    after: usize,
    duration: Duration,
    thread: Sleeper,
}

/// Which thread of the device sleeps late.
#[cfg(test)]
#[derive(Debug, Clone, Copy)]
enum Sleeper {
    /// The thread that writes into the buffer: the buffer may run dry.
    Writer,
    /// The render thread: the buffer plays later.
    Render,
}

#[cfg(test)]
impl DeviceOutput {
    /// This output, whose writing thread sleeps `late` between two looks
    /// once `after` of a speech is written.
    pub(crate) fn waking_late(self, after: Duration, late: Duration) -> Self {
        self.late(after, late, Sleeper::Writer)
    }

    /// This output, whose device's render thread sleeps `late` before a
    /// period once `after` of a speech is written.
    pub(crate) fn rendering_late(self, after: Duration, late: Duration) -> Self {
        self.late(after, late, Sleeper::Render)
    }

    fn late(mut self, after: Duration, duration: Duration, thread: Sleeper) -> Self {
        self.late = Some(Late {
            after: samples_in(after, self.sample_rate),
            duration,
            thread,
        });
        self
    }

    /// How long the writer waits between two looks once `written` samples
    /// are in, and the render thread's lateness set when it is due.
    fn wait_after(&mut self, written: usize, wait: Duration) -> Duration {
        match self.late {
            Some(late) if written >= late.after => {
                self.late = None;
                match late.thread {
                    Sleeper::Writer => late.duration,
                    Sleeper::Render => {
                        let ns = u64::try_from(late.duration.as_nanos()).unwrap_or(u64::MAX);
                        self.shared.late_render_ns.store(ns, Ordering::Release);
                        wait
                    }
                }
            }
            _ => wait,
        }
    }
}

impl AudioOutput for DeviceOutput {
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        if speech.sample_rate != self.sample_rate {
            return Err(OutputError::Device(format!(
                "speech at {} Hz on a device at {} Hz",
                speech.sample_rate, self.sample_rate
            )));
        }
        self.shared.fed.store(true, Ordering::Release);
        let _fed = Fed(&self.shared.fed);
        let mut rest = speech.samples.as_slice();
        // Half a period between two looks at the buffer: `stop` is checked
        // every 5 ms of audio, within the port's 10 ms.
        let wait = CALLBACK_PERIOD / 2;
        while !rest.is_empty() {
            if stop.is_cancelled() {
                return Ok(());
            }
            {
                let mut buffer = self.shared.buffer.lock();
                let take = (self.shared.capacity - buffer.len()).min(rest.len());
                buffer.extend(&rest[..take]);
                rest = &rest[take..];
            }
            if !rest.is_empty() {
                #[cfg(test)]
                let wait = self.wait_after(speech.samples.len() - rest.len(), wait);
                std::thread::sleep(wait);
            }
        }
        Ok(())
    }
}

/// Clears the device's `fed` flag when `play` returns, whichever way.
struct Fed<'a>(&'a AtomicBool);

impl Drop for Fed<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn samples_in(duration: Duration, rate: u32) -> usize {
    usize::try_from(duration.as_micros() * u128::from(rate) / 1_000_000).unwrap_or(usize::MAX)
}

fn duration_of(samples: usize, rate: u32) -> Duration {
    let micros = u128::try_from(samples).unwrap_or(u128::MAX) * 1_000_000 / u128::from(rate);
    Duration::from_micros(u64::try_from(micros).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(seconds: f64, rate: u32) -> Speech {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a few seconds of samples"
        )]
        let len = (seconds * f64::from(rate)) as usize;
        Speech {
            samples: vec![0.25; len],
            sample_rate: rate,
        }
    }

    #[test]
    fn plays_in_real_time_and_notes_the_end_of_the_sound() {
        let device = PacedDevice::start(16_000, Duration::from_millis(20)).unwrap();
        let mut output = device.output();
        let started = Instant::now();
        output
            .play(&tone(0.3, 16_000), &CancellationToken::new())
            .unwrap();
        // `play` returns once the last sample is in the buffer: the buffer
        // still sounds.
        let returned = started.elapsed();
        assert!(returned >= Duration::from_millis(250), "{returned:?}");
        std::thread::sleep(Duration::from_millis(600));
        let end = device.last_sound().unwrap().duration_since(started);
        // Lower bounds only, and an upper one of the right order of size:
        // a loaded macOS runner wakes the render thread late, so the device
        // plays slower than real time, and the sound ended 130 ms after
        // `play` returned with a 20 ms buffer (JAR-123's CI).
        assert!(
            end >= Duration::from_millis(290) && end >= returned,
            "sound ended {end:?} after the start, play returned at {returned:?}"
        );
        assert!(
            end <= returned + Duration::from_millis(500),
            "sound ended {end:?} after the start, play returned at {returned:?}"
        );
    }

    #[test]
    fn a_stop_leaves_only_the_buffer_to_play() {
        let device = PacedDevice::start(16_000, Duration::from_millis(20)).unwrap();
        let mut output = device.output();
        let stop = CancellationToken::new();
        let cancel = stop.clone();
        let stopper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            let at = Instant::now();
            cancel.cancel();
            at
        });
        output.play(&tone(2.0, 16_000), &stop).unwrap();
        let stopped_at = stopper.join().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let silence = device.last_sound().unwrap().duration_since(stopped_at);
        // Without the stop, sound would go on for 1.8 s; with it, the 20 ms
        // buffer, a 5 ms look and a 10 ms period at most, plus scheduling:
        // about 35 ms. The limit sits far from both, for a loaded runner.
        assert!(silence <= Duration::from_millis(300), "{silence:?}");
    }

    #[test]
    fn a_speech_at_another_rate_is_refused() {
        let device = PacedDevice::start(16_000, Duration::from_millis(20)).unwrap();
        let error = device
            .output()
            .play(&tone(0.1, 22_050), &CancellationToken::new())
            .unwrap_err();
        assert!(matches!(error, OutputError::Device(_)));
    }
}
