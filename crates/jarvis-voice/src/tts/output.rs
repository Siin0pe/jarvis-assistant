//! The loudspeaker: [`SystemOutput`] plays the speaker's sentences through
//! cpal (WASAPI, ALSA, Core Audio), on the system's default output.
//!
//! ```text
//! playback thread ──► rubato ──► rtrb ring (100 ms) ──► cpal callback ──► device
//!                                 ▲ flushed at a stop
//! ```
//!
//! The callback only copies from a wait-free ring: no lock, no allocation,
//! no log. A stop raises a flag that the callback reads before its next
//! copy and empties the ring: what was queued is never heard.

mod resample;
mod ring;

use std::sync::Arc;

use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{FromSample, I24, SampleFormat, SizedSample, U24};
use tokio_util::sync::CancellationToken;

use super::ports::{AudioOutput, OutputError, Speech};
use crate::capture::is_glitch;
use crate::clock::Clock;
use resample::SentenceResampler;
use ring::{Failures, Feed, Tap};

/// The system's default loudspeaker. Opened at start, so a machine
/// without one says so before the first answer; opened again at the next
/// sentence after the device went away.
pub struct SystemOutput {
    stream: Option<Running>,
    /// The time the wait for room in the ring is measured on.
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for SystemOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemOutput")
            .field("open", &self.stream.is_some())
            .finish_non_exhaustive()
    }
}

/// An open output stream and the ring that feeds it.
struct Running {
    // Dropped first: the callback stops before the ring goes.
    _stream: cpal::Stream,
    feed: Feed,
    resampler: SentenceResampler,
}

impl SystemOutput {
    /// Opens the system's default output, its waits measured on `clock`.
    ///
    /// # Errors
    ///
    /// [`OutputError::Device`] when there is no output or the system
    /// refuses it.
    pub fn open(clock: Arc<dyn Clock>) -> Result<Self, OutputError> {
        Ok(Self {
            stream: Some(Running::open(Arc::clone(&clock))?),
            clock,
        })
    }
}

impl AudioOutput for SystemOutput {
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        self.play_part(speech, stop)?;
        self.end_sentence(stop)
    }

    fn play_part(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        let running = self.running()?;
        let samples = running
            .resampler
            .part(&speech.samples, speech.sample_rate)?;
        running.feed.play(&samples, stop)
    }

    fn end_sentence(&mut self, stop: &CancellationToken) -> Result<(), OutputError> {
        let Some(running) = self.stream.as_mut() else {
            return Ok(());
        };
        if stop.is_cancelled() {
            running.resampler.drop_sentence();
            return Ok(());
        }
        let rest = running.resampler.end()?;
        running.feed.play(&rest, stop)
    }

    fn finish(&mut self, stop: &CancellationToken) -> Result<(), OutputError> {
        if let Some(running) = &self.stream {
            running.feed.finish(stop);
        }
        Ok(())
    }
}

impl SystemOutput {
    /// The stream, opened again if it died.
    fn running(&mut self) -> Result<&mut Running, OutputError> {
        Ok(match self.stream.take() {
            Some(running) if !running.feed.failed() => self.stream.insert(running),
            // A dead stream is dropped first, which frees the device.
            _ => {
                let running = self.stream.insert(Running::open(Arc::clone(&self.clock))?);
                tracing::info!("audio output opened again");
                running
            }
        })
    }
}

impl Running {
    fn open(clock: Arc<dyn Clock>) -> Result<Self, OutputError> {
        let host = cpal::default_host();
        let device_out = host
            .default_output_device()
            .ok_or_else(|| device("no audio output"))?;
        let config = device_out
            .default_output_config()
            .map_err(|e| device(&format!("reading the output format: {e}")))?;
        let sample_rate = config.sample_rate();
        let channels = usize::from(config.channels().max(1));
        let (feed, tap, failures) = ring::channel(sample_rate, clock);
        let out = Output {
            device: &device_out,
            config: &config,
            channels,
        };
        let stream = match config.sample_format() {
            SampleFormat::F32 => out.build::<f32>(tap, failures),
            SampleFormat::F64 => out.build::<f64>(tap, failures),
            SampleFormat::I8 => out.build::<i8>(tap, failures),
            SampleFormat::I16 => out.build::<i16>(tap, failures),
            SampleFormat::I24 => out.build::<I24>(tap, failures),
            SampleFormat::I32 => out.build::<i32>(tap, failures),
            SampleFormat::I64 => out.build::<i64>(tap, failures),
            SampleFormat::U8 => out.build::<u8>(tap, failures),
            SampleFormat::U16 => out.build::<u16>(tap, failures),
            SampleFormat::U24 => out.build::<U24>(tap, failures),
            SampleFormat::U32 => out.build::<u32>(tap, failures),
            SampleFormat::U64 => out.build::<u64>(tap, failures),
            other => Err(device(&format!("unsupported output sample format {other}"))),
        }?;
        stream
            .play()
            .map_err(|e| device(&format!("starting the output: {e}")))?;
        tracing::info!(sample_rate, channels, "audio output opened");
        Ok(Self {
            _stream: stream,
            feed,
            resampler: SentenceResampler::new(sample_rate),
        })
    }
}

/// The device a stream is built on.
struct Output<'a> {
    device: &'a cpal::Device,
    config: &'a cpal::SupportedStreamConfig,
    channels: usize,
}

impl Output<'_> {
    fn build<T>(&self, mut tap: Tap, failures: Failures) -> Result<cpal::Stream, OutputError>
    where
        T: SizedSample + FromSample<f32> + Send + 'static,
    {
        let channels = self.channels;
        let on_data = move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            tap.fill(data, channels, T::from_sample_);
        };
        let on_error = move |error: cpal::Error| {
            if is_glitch(error.kind()) {
                tracing::debug!(%error, "audio output glitch");
            } else {
                failures.fail(format!("audio output stopped: {error}"));
            }
        };
        self.device
            .build_output_stream::<T, _, _>(self.config.config(), on_data, on_error, None)
            .map_err(|e| device(&format!("opening the output: {e}")))
    }
}

fn device(reason: &str) -> OutputError {
    OutputError::Device(reason.to_owned())
}
