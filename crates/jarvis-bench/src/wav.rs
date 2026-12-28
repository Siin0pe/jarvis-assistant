//! WAV files, read and written with [`hound`]: 16 kHz mono for the
//! recordings a bench replays, the voice's own rate for synthesized speech.

use std::path::Path;

/// Sample rate of every recording a bench replays, in hertz: the rate of
/// the microphone stream and of the models (spec §6.1). The same value as
/// `jarvis_voice::SAMPLE_RATE`: change both together.
pub const SAMPLE_RATE: u32 = 16_000;

/// Length of `samples` samples at [`SAMPLE_RATE`], in seconds.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "sample counts stay far below 2^52"
)]
pub fn seconds(samples: usize) -> f64 {
    samples as f64 / f64::from(SAMPLE_RATE)
}

/// The sample at which `seconds` of a recording have been heard; 0 before
/// its start. The inverse of [`seconds`].
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a time in a recording, at least 0 and far below usize::MAX samples"
)]
pub fn sample_at(seconds: f64) -> usize {
    (seconds * f64::from(SAMPLE_RATE)).round().max(0.0) as usize
}

/// Error while reading or writing a WAV file.
#[derive(Debug, thiserror::Error)]
pub enum WavError {
    /// The file cannot be read or written as WAV.
    #[error("wav file")]
    Wav(#[from] hound::Error),
    /// The file is not 16 kHz mono, 16-bit integer or 32-bit float.
    #[error(
        "{channels} channel(s) at {rate} Hz, {bits}-bit {format}: a bench needs 16 kHz mono, 16-bit or float"
    )]
    Format {
        /// Channels of the file.
        channels: u16,
        /// Sample rate of the file.
        rate: u32,
        /// Bits per sample.
        bits: u16,
        /// `int` or `float`.
        format: &'static str,
    },
}

/// Reads a 16 kHz mono WAV file into samples in [-1, 1].
///
/// Another rate or more channels is an error, never converted: a bench
/// measures the audio the engine will get, and resampling is not part of it.
///
/// # Errors
///
/// [`WavError::Wav`] for an unreadable file, [`WavError::Format`] for one
/// that is not 16 kHz mono, 16-bit integer or 32-bit float.
pub fn read(path: &Path) -> Result<Vec<f32>, WavError> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let format = match spec.sample_format {
        hound::SampleFormat::Int => "int",
        hound::SampleFormat::Float => "float",
    };
    let supported = spec.channels == 1
        && spec.sample_rate == SAMPLE_RATE
        && matches!(
            (spec.sample_format, spec.bits_per_sample),
            (hound::SampleFormat::Int, 16) | (hound::SampleFormat::Float, 32)
        );
    if !supported {
        return Err(WavError::Format {
            channels: spec.channels,
            rate: spec.sample_rate,
            bits: spec.bits_per_sample,
            format,
        });
    }
    let samples = match spec.sample_format {
        hound::SampleFormat::Int => reader
            .samples::<i16>()
            .map(|sample| sample.map(|s| f32::from(s) / 32_768.0))
            .collect::<Result<_, _>>()?,
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>()?,
    };
    Ok(samples)
}

/// Writes samples in [-1, 1] as a 16 kHz mono 16-bit WAV file.
///
/// # Errors
///
/// [`WavError::Wav`] when the file cannot be written.
pub fn write(path: &Path, samples: &[f32]) -> Result<(), WavError> {
    write_at(path, samples, SAMPLE_RATE)
}

/// Writes samples in [-1, 1] as a mono 16-bit WAV file at `sample_rate`:
/// synthesized speech keeps the voice's rate.
///
/// # Errors
///
/// [`WavError::Wav`] when the file cannot be written.
pub fn write_at(path: &Path, samples: &[f32], sample_rate: u32) -> Result<(), WavError> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for &sample in samples {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "clamped to the i16 range first"
        )]
        writer.write_sample((sample.clamp(-1.0, 1.0) * 32_767.0).round() as i16)?;
    }
    writer.finalize()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{SAMPLE_RATE, WavError, read, write, write_at};

    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        write(&path, &[0.0, 0.5, -1.0, 2.0]).unwrap();
        let samples = read(&path).unwrap();
        assert_eq!(samples.len(), 4);
        assert!((samples[1] - 0.5).abs() < 1e-4);
        assert!((samples[2] + 1.0).abs() < 1e-4);
        assert!((samples[3] - 1.0).abs() < 1e-4, "clamped");
    }

    #[test]
    fn writes_speech_at_its_own_rate() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("voice.wav");
        write_at(&path, &[0.25; 24], 24_000).unwrap();
        let reader = hound::WavReader::open(&path).unwrap();
        assert_eq!(reader.spec().sample_rate, 24_000);
        assert_eq!(reader.duration(), 24);
    }

    #[test]
    fn refuses_another_rate_or_stereo() {
        let dir = tempfile::tempdir().unwrap();
        for (channels, rate) in [(1, 22_050), (2, SAMPLE_RATE)] {
            let path = dir.path().join(format!("{channels}-{rate}.wav"));
            let spec = hound::WavSpec {
                channels,
                sample_rate: rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let mut writer = hound::WavWriter::create(&path, spec).unwrap();
            writer.write_sample(0_i16).unwrap();
            writer.write_sample(0_i16).unwrap();
            writer.finalize().unwrap();
            assert!(matches!(read(&path), Err(WavError::Format { .. })));
        }
    }
}
