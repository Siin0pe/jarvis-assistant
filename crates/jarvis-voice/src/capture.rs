//! Microphone capture, as 16 kHz mono samples (spec §6.1).
//!
//! The audio callback mixes the microphone down to mono and writes it into
//! a wait-free ring ([`rtrb`]); the listening thread reads the ring with
//! [`AudioCapture::read`], which resamples to 16 kHz. Nothing is written to
//! disk (§6.1).

mod backend;
mod error;
mod processed;
mod system;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use jarvis_protocol::AudioDevice;

use backend::SinkState;
pub use backend::{AudioBackend, InputDevice, SampleSink, StopReporter, StreamFormat};
pub use error::CaptureError;
use processed::GateSignature;
pub(crate) use processed::GatedMicrophones;

use crate::resample::{ResampleError, Resampler};
use crate::vad::samples_in;
pub use system::SystemAudio;
pub(crate) use system::is_glitch;

/// Which microphone to capture, and how much audio may wait for the reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureSettings {
    /// The microphone's [`AudioDevice::id`] (`CoreSettings::input_device`);
    /// `None` for the system default.
    pub device: Option<String>,
    /// How much audio the ring holds while the listening thread is busy.
    /// Past it, the newest audio is dropped and counted in
    /// [`ReadReport::dropped`].
    pub buffer: Duration,
}

/// What one [`AudioCapture::read`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ReadReport {
    /// 16 kHz samples appended.
    pub samples: usize,
    /// Microphone frames dropped since the last read because the ring was
    /// full: the listening thread fell behind.
    pub dropped: u64,
    /// The microphone's signal showed a noise gate's signature, for the
    /// first time in this capture: a suppressor reshapes the voice
    /// (`AudioDevice::processed`).
    pub gated: bool,
}

/// A running microphone capture. Dropping it stops the microphone.
pub struct AudioCapture {
    // Dropped first (fields drop in order): the callback stops before the
    // ring goes.
    _stream: Box<dyn Send>,
    device: AudioDevice,
    format: StreamFormat,
    consumer: rtrb::Consumer<f32>,
    state: Arc<SinkState>,
    resampler: Resampler,
    /// Reads the native samples for a noise gate's signature.
    signature: GateSignature,
}

impl std::fmt::Debug for AudioCapture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioCapture")
            .field("device", &self.device)
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

impl AudioCapture {
    /// Opens the microphone of `settings` and starts capturing.
    ///
    /// # Errors
    ///
    /// [`CaptureError::InvalidSettings`] for a buffer shorter than one
    /// sample, and the errors of [`AudioBackend::open_input`] and
    /// [`InputDevice::start`].
    pub fn start(
        backend: &dyn AudioBackend,
        settings: &CaptureSettings,
    ) -> Result<Self, CaptureError> {
        let input = backend.open_input(settings.device.as_deref())?;
        let device = input.device().clone();
        let format = input.format();
        if format.sample_rate == 0 || format.channels == 0 {
            return Err(CaptureError::Backend {
                reason: format!("unusable microphone format {format:?}"),
            });
        }
        let capacity = ring_capacity(settings.buffer, format.sample_rate)?;
        let resampler = Resampler::new(format.sample_rate).map_err(resample_failed)?;
        let (producer, consumer) = rtrb::RingBuffer::new(capacity);
        let state = Arc::new(SinkState::default());
        let sink = SampleSink::new(producer, format.channels, Arc::clone(&state));
        let stream = input.start(sink)?;
        tracing::info!(
            device = %device.name,
            sample_rate = format.sample_rate,
            channels = format.channels,
            resample_block_frames = resampler.block_frames(),
            "microphone capture started"
        );
        Ok(Self {
            _stream: stream,
            device,
            format,
            consumer,
            state,
            resampler,
            signature: GateSignature::new(format.sample_rate),
        })
    }

    /// The microphone being captured.
    #[must_use]
    pub fn device(&self) -> &AudioDevice {
        &self.device
    }

    /// The microphone's native format.
    #[must_use]
    pub fn format(&self) -> StreamFormat {
        self.format
    }

    /// Takes the audio captured since the last call and appends it to `out`
    /// as 16 kHz mono samples. Never blocks: the listening thread calls it
    /// at its own pace.
    ///
    /// # Errors
    ///
    /// Once the stream stopped and its last audio was read (that audio is
    /// still appended to `out`): [`CaptureError::DeviceLost`] for a
    /// microphone gone, [`CaptureError::Interrupted`] for a stream to open
    /// again, [`CaptureError::Backend`] for a stream the system stopped. And
    /// [`CaptureError::Backend`] when resampling fails.
    pub fn read(&mut self, out: &mut Vec<f32>) -> Result<ReadReport, CaptureError> {
        // Read the stop first: what the callback wrote before it is in the
        // ring and is read below, so no audio is lost to the race.
        let stopped = self.state.stopped.get().cloned().or_else(|| {
            self.consumer
                .is_abandoned()
                .then(|| CaptureError::DeviceLost {
                    reason: "the audio stream ended".to_owned(),
                })
        });
        let before = out.len();
        let mut gated = false;
        let available = self.consumer.slots();
        if available > 0 {
            let chunk =
                self.consumer
                    .read_chunk(available)
                    .map_err(|error| CaptureError::Backend {
                        reason: format!("ring read: {error}"),
                    })?;
            let (first, second) = chunk.as_slices();
            let in_first = self.signature.feed(first);
            gated = self.signature.feed(second) || in_first;
            self.resampler
                .process(first, out)
                .map_err(resample_failed)?;
            self.resampler
                .process(second, out)
                .map_err(resample_failed)?;
            chunk.commit_all();
        }
        let dropped = self.state.dropped.swap(0, Ordering::Relaxed);
        if dropped > 0 {
            tracing::warn!(
                dropped,
                "microphone audio dropped: the listening thread fell behind"
            );
        }
        if let Some(error) = stopped {
            tracing::warn!(device = %self.device.name, %error, "microphone capture stopped");
            return Err(error);
        }
        Ok(ReadReport {
            samples: out.len() - before,
            dropped,
            gated,
        })
    }
}

/// A resampling failure, as the capture reports it.
#[expect(
    clippy::needless_pass_by_value,
    reason = "used as `map_err(resample_failed)`"
)]
fn resample_failed(error: ResampleError) -> CaptureError {
    CaptureError::Backend {
        reason: error.to_string(),
    }
}

/// Frames the ring holds for `buffer` of audio at `sample_rate`.
fn ring_capacity(buffer: Duration, sample_rate: u32) -> Result<usize, CaptureError> {
    match samples_in(buffer, sample_rate) {
        Some(0) => Err(CaptureError::InvalidSettings {
            reason: format!("buffer of {buffer:?} holds no sample at {sample_rate} Hz"),
        }),
        Some(frames) => Ok(frames),
        None => Err(CaptureError::InvalidSettings {
            reason: format!("buffer of {buffer:?} is too large"),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_holds_the_buffer_at_the_native_rate() {
        assert_eq!(
            ring_capacity(Duration::from_millis(500), 48_000),
            Ok(24_000)
        );
        assert_eq!(ring_capacity(Duration::from_secs(2), 44_100), Ok(88_200));
    }

    #[test]
    fn a_buffer_without_a_sample_is_refused() {
        assert!(matches!(
            ring_capacity(Duration::from_micros(10), 16_000),
            Err(CaptureError::InvalidSettings { .. })
        ));
    }
}
