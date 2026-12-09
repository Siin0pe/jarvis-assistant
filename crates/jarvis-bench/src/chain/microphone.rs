//! A microphone without a device: an [`AudioBackend`] whose capture plays
//! a recording in a loop, one callback every 10 ms of audio, at the pace a
//! sound card would. The machine of the benches has no sound device, so the
//! capture chain ([`jarvis_voice::AudioCapture`]: ring, mono mix and
//! resampling) runs as Jarvis runs it, fed by this thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use jarvis_protocol::AudioDevice;
use jarvis_voice::clock::Clock;
use jarvis_voice::{AudioBackend, CaptureError, InputDevice, SampleSink, StreamFormat};

/// One audio callback per this much audio: WASAPI's default device period
/// in shared mode (`IAudioClient::GetDevicePeriod`, Microsoft's docs) and a
/// common ALSA and Core Audio period.
pub const CALLBACK_PERIOD: Duration = Duration::from_millis(10);

/// A microphone that plays `samples` in a loop at `format`'s rate.
#[derive(Debug, Clone)]
pub struct PacedMicrophone {
    device: AudioDevice,
    format: StreamFormat,
    /// Interleaved frames, shared by every capture started.
    samples: Arc<[f32]>,
    /// The time the stream advances on: the system's (JAR-129).
    clock: Arc<dyn Clock>,
}

impl PacedMicrophone {
    /// A microphone of `format` that plays the interleaved `samples` in a
    /// loop, its stream paced on `clock`: the system's in the bench
    /// (JAR-129).
    ///
    /// # Errors
    ///
    /// [`CaptureError::InvalidSettings`] when `samples` is empty or does not
    /// hold whole frames, or the format holds a 10 ms callback of no frame.
    pub fn new(
        samples: Vec<f32>,
        format: StreamFormat,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, CaptureError> {
        let channels = usize::from(format.channels);
        if samples.is_empty() || channels == 0 || !samples.len().is_multiple_of(channels) {
            return Err(CaptureError::InvalidSettings {
                reason: format!(
                    "{} samples do not make whole frames of {channels} channels",
                    samples.len()
                ),
            });
        }
        if frames_in_callback(0, format.sample_rate) == 0 {
            return Err(CaptureError::InvalidSettings {
                reason: format!("{} Hz gives no frame per callback", format.sample_rate),
            });
        }
        Ok(Self {
            device: AudioDevice {
                id: "paced".to_owned(),
                name: "Paced recording".to_owned(),
                is_default: true,
            },
            format,
            samples: samples.into(),
            clock,
        })
    }
}

impl AudioBackend for PacedMicrophone {
    fn input_devices(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        Ok(vec![self.device.clone()])
    }

    fn open_input(&self, id: Option<&str>) -> Result<Box<dyn InputDevice>, CaptureError> {
        match id {
            Some(id) if id != self.device.id => Err(CaptureError::DeviceNotFound { id: id.into() }),
            _ => Ok(Box::new(self.clone())),
        }
    }
}

impl InputDevice for PacedMicrophone {
    fn device(&self) -> &AudioDevice {
        &self.device
    }

    fn format(&self) -> StreamFormat {
        self.format
    }

    fn start(self: Box<Self>, sink: SampleSink) -> Result<Box<dyn Send>, CaptureError> {
        let PacedMicrophone {
            format,
            samples,
            clock,
            ..
        } = *self;
        let closed = Arc::new(AtomicBool::new(false));
        let worker_closed = Arc::clone(&closed);
        let worker_clock = Arc::clone(&clock);
        let thread = std::thread::Builder::new()
            .name("bench-microphone".to_owned())
            .spawn(move || {
                let _worker = worker_clock.register_worker();
                let mut sink = sink;
                let channels = usize::from(format.channels);
                let rate = format.sample_rate;
                let mut position = 0;
                let mut buffer = Vec::with_capacity((frames_in_callback(0, rate) + 1) * channels);
                // Absolute deadlines: a late wake-up does not slow the
                // stream down, as a sound card's clock would not.
                let mut next = worker_clock.now();
                for callback_index in 0_u64.. {
                    if worker_closed.load(Ordering::Acquire) {
                        return;
                    }
                    let callback = frames_in_callback(callback_index, rate) * channels;
                    buffer.clear();
                    while buffer.len() < callback {
                        let take = (callback - buffer.len()).min(samples.len() - position);
                        buffer.extend_from_slice(&samples[position..position + take]);
                        position = (position + take) % samples.len();
                    }
                    sink.push_interleaved(&buffer, |sample| sample);
                    next += CALLBACK_PERIOD;
                    worker_clock.sleep(next.saturating_sub(worker_clock.now()));
                }
            })
            .map_err(|error| CaptureError::Backend {
                reason: format!("cannot start the microphone thread: {error}"),
            })?;
        Ok(Box::new(Stream {
            closed,
            clock,
            thread: Some(thread),
        }))
    }
}

/// Frames of the `index`th callback at `sample_rate`: the frames due by its
/// end less those due by its start, so a rate that is not a whole number of
/// frames per period (22,050 Hz) keeps its exact pace over time.
pub(crate) fn frames_in_callback(index: u64, sample_rate: u32) -> usize {
    let period = CALLBACK_PERIOD.as_micros();
    let due = |callbacks: u64| u128::from(callbacks) * period * u128::from(sample_rate) / 1_000_000;
    usize::try_from(due(index + 1) - due(index)).unwrap_or(usize::MAX)
}

/// The running stream: dropping it stops the thread, at once.
struct Stream {
    /// Set by a drop: the thread returns at its next look.
    closed: Arc<AtomicBool>,
    /// The clock whose sleeper a drop wakes, so the stop is not a period
    /// late (JAR-129).
    clock: Arc<dyn Clock>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
        // Wakes the callback's sleep, which then sees `closed`.
        self.clock.wake();
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!("the microphone thread panicked");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use jarvis_voice::clock::SystemClock;

    use super::*;
    use jarvis_voice::{AudioCapture, CaptureSettings};

    fn mono(rate: u32) -> StreamFormat {
        StreamFormat {
            sample_rate: rate,
            channels: 1,
        }
    }

    /// The system's clock: this test checks the microphone's real pace
    /// (ADR-0068).
    fn clock() -> Arc<dyn Clock> {
        Arc::new(SystemClock::start())
    }

    #[test]
    fn plays_the_recording_at_its_rate_in_a_loop() {
        // 0.1 s of a ramp at 16 kHz: the capture keeps the rate.
        let ramp: Vec<f32> = (0..1_600_u16).map(|i| f32::from(i) / 1_600.0).collect();
        let microphone = PacedMicrophone::new(ramp.clone(), mono(16_000), clock()).unwrap();
        let settings = CaptureSettings {
            device: None,
            buffer: Duration::from_secs(2),
        };
        let mut capture = AudioCapture::start(&microphone, &settings).unwrap();
        let started = Instant::now();
        std::thread::sleep(Duration::from_millis(500));
        let mut samples = Vec::new();
        capture.read(&mut samples).unwrap();
        let elapsed = started.elapsed().as_secs_f64();
        // Paced: about 0.5 s of audio, never more than the time elapsed
        // allows (one callback ahead at most), and not far less.
        let seconds = crate::wav::seconds(samples.len());
        assert!(seconds <= elapsed + 0.011, "{seconds} s in {elapsed} s");
        assert!(seconds >= 0.4, "{seconds} s in {elapsed} s");
        // In a loop: the second turn starts over.
        assert_eq!(samples[..1_600], ramp[..]);
        assert_eq!(samples[1_600..3_200], ramp[..]);
    }

    #[test]
    fn a_rate_of_fractional_frames_per_callback_keeps_its_pace() {
        // 22,050 Hz is 220.5 frames per 10 ms: one second is 22,050 frames.
        let second: usize = (0..100).map(|i| frames_in_callback(i, 22_050)).sum();
        assert_eq!(second, 22_050);
        assert_eq!(frames_in_callback(0, 48_000), 480);
    }

    #[test]
    fn a_recording_of_partial_frames_is_refused() {
        let stereo = StreamFormat {
            sample_rate: 48_000,
            channels: 2,
        };
        assert!(PacedMicrophone::new(vec![0.0; 3], stereo, clock()).is_err());
        assert!(PacedMicrophone::new(Vec::new(), mono(16_000), clock()).is_err());
        assert!(PacedMicrophone::new(vec![0.0; 10], mono(50), clock()).is_err());
    }
}
