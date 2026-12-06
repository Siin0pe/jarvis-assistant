//! The loudspeaker: [`SystemOutput`] plays the speaker's sentences through
//! cpal (WASAPI, ALSA, Core Audio), on the system's default output.
//!
//! ```text
//! playback thread ──► resample ──► rtrb ring (100 ms) ──► cpal callback ──► device
//!                                   ▲ flushed at a stop
//! ```
//!
//! The callback only copies from a wait-free ring: no lock, no allocation,
//! no log. A stop raises a flag that the callback reads before its next
//! copy and empties the ring: what was queued is never heard.

mod ring;

use std::sync::Arc;

use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{FromSample, I24, SampleFormat, SizedSample, U24};
use tokio_util::sync::CancellationToken;

use super::ports::{AudioOutput, OutputError, Speech};
use ring::{Feed, Shared, Tap};

/// The system's default loudspeaker. Opened at start, so a machine
/// without one says so before the first answer; opened again at the next
/// sentence after the device went away.
pub struct SystemOutput {
    stream: Option<Running>,
}

impl std::fmt::Debug for SystemOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemOutput")
            .field("sample_rate", &self.stream.as_ref().map(|s| s.sample_rate))
            .finish_non_exhaustive()
    }
}

/// An open output stream and the ring that feeds it.
struct Running {
    // Dropped first: the callback stops before the ring goes.
    _stream: cpal::Stream,
    feed: Feed,
    shared: Arc<Shared>,
    sample_rate: u32,
}

impl SystemOutput {
    /// Opens the system's default output.
    ///
    /// # Errors
    ///
    /// [`OutputError::Device`] when there is no output or the system
    /// refuses it.
    pub fn open() -> Result<Self, OutputError> {
        Ok(Self {
            stream: Some(Running::open()?),
        })
    }
}

impl AudioOutput for SystemOutput {
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        if self
            .stream
            .as_ref()
            .is_none_or(|running| running.shared.failure().is_some())
        {
            // Dropping the dead stream first frees the device.
            self.stream = None;
            self.stream = Some(Running::open()?);
            tracing::info!("audio output opened again");
        }
        let Some(running) = self.stream.as_mut() else {
            return Err(device("no audio output"));
        };
        let samples = ring::resample(&speech.samples, speech.sample_rate, running.sample_rate);
        running.feed.play(&samples, stop, &running.shared)
    }
}

impl Running {
    fn open() -> Result<Self, OutputError> {
        let host = cpal::default_host();
        let device_out = host
            .default_output_device()
            .ok_or_else(|| device("no audio output"))?;
        let config = device_out
            .default_output_config()
            .map_err(|e| device(&format!("reading the output format: {e}")))?;
        let sample_rate = config.sample_rate();
        let channels = usize::from(config.channels().max(1));
        let shared = Arc::new(Shared::default());
        let (feed, tap) = ring::channel(sample_rate);
        let stream = match config.sample_format() {
            SampleFormat::F32 => build::<f32>(&device_out, &config, tap, channels, &shared),
            SampleFormat::F64 => build::<f64>(&device_out, &config, tap, channels, &shared),
            SampleFormat::I8 => build::<i8>(&device_out, &config, tap, channels, &shared),
            SampleFormat::I16 => build::<i16>(&device_out, &config, tap, channels, &shared),
            SampleFormat::I24 => build::<I24>(&device_out, &config, tap, channels, &shared),
            SampleFormat::I32 => build::<i32>(&device_out, &config, tap, channels, &shared),
            SampleFormat::U8 => build::<u8>(&device_out, &config, tap, channels, &shared),
            SampleFormat::U16 => build::<u16>(&device_out, &config, tap, channels, &shared),
            SampleFormat::U24 => build::<U24>(&device_out, &config, tap, channels, &shared),
            SampleFormat::U32 => build::<u32>(&device_out, &config, tap, channels, &shared),
            other => Err(device(&format!("unsupported output sample format {other}"))),
        }?;
        stream
            .play()
            .map_err(|e| device(&format!("starting the output: {e}")))?;
        tracing::info!(sample_rate, channels, "audio output opened");
        Ok(Self {
            _stream: stream,
            feed,
            shared,
            sample_rate,
        })
    }
}

fn build<T>(
    device_out: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    mut tap: Tap,
    channels: usize,
    shared: &Arc<Shared>,
) -> Result<cpal::Stream, OutputError>
where
    T: SizedSample + FromSample<f32> + Send + 'static,
{
    let on_data = {
        let shared = Arc::clone(shared);
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            tap.fill(data, channels, &shared, T::from_sample_);
        }
    };
    let on_error = {
        let shared = Arc::clone(shared);
        move |error: cpal::Error| match error.kind() {
            cpal::ErrorKind::Xrun
            | cpal::ErrorKind::DeviceChanged
            | cpal::ErrorKind::RealtimeDenied => {
                tracing::debug!(%error, "audio output glitch");
            }
            _ => shared.fail(format!("audio output stopped: {error}")),
        }
    };
    device_out
        .build_output_stream::<T, _, _>(config.config(), on_data, on_error, None)
        .map_err(|e| device(&format!("opening the output: {e}")))
}

fn device(reason: &str) -> OutputError {
    OutputError::Device(reason.to_owned())
}
