//! Resampling of the microphone's mono frames to 16 kHz, with rubato's
//! synchronous FFT resampler (fixed ratio, the microphone's clock).

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler as _};

use super::error::CaptureError;
use crate::vad::SAMPLE_RATE;

/// Frames fed to the resampler at once: about 10 ms of the microphone,
/// rounded up to a whole FFT block (see [`block_frames`]).
const BLOCKS_PER_SECOND: u32 = 100;

/// The input block: [`BLOCKS_PER_SECOND`] rounded up to a multiple of the
/// smallest block rubato's FFT takes from this rate (`rate / gcd(rate,
/// 16 kHz)`: 441 at 44.1 kHz and 22.05 kHz). A block of exactly whole FFT
/// blocks leaves no frame waiting inside rubato.
fn block_frames(in_rate: u32) -> u32 {
    let (mut a, mut b) = (in_rate, SAMPLE_RATE);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let smallest = in_rate / a;
    (in_rate / BLOCKS_PER_SECOND).div_ceil(smallest).max(1) * smallest
}

/// Turns mono frames at the microphone's rate into 16 kHz mono samples.
pub(crate) enum Resampler {
    /// The microphone already captures at 16 kHz.
    Passthrough,
    /// Any other rate.
    Fft(Box<FftState>),
}

pub(crate) struct FftState {
    fft: Fft<f32>,
    /// Input waiting for a full block.
    pending: Vec<f32>,
    /// One block of output.
    output: Vec<f32>,
    /// Length of an input block, in milliseconds: the latency it adds.
    block_ms: u32,
    /// Output frames still to skip: the resampler's delay, so the first
    /// sample out is the first sample in.
    to_skip: usize,
}

impl Resampler {
    /// A resampler from `in_rate` to 16 kHz.
    pub(crate) fn new(in_rate: u32) -> Result<Self, CaptureError> {
        if in_rate == SAMPLE_RATE {
            return Ok(Self::Passthrough);
        }
        let backend = |error: &dyn std::fmt::Display| CaptureError::Backend {
            reason: format!("no resampler from {in_rate} Hz to 16 kHz: {error}"),
        };
        let block = block_frames(in_rate);
        let chunk = usize::try_from(block).map_err(|error| backend(&error))?;
        let fft = Fft::<f32>::new(
            in_rate as usize,
            SAMPLE_RATE as usize,
            chunk,
            1,
            FixedSync::Input,
        )
        .map_err(|error| backend(&error))?;
        Ok(Self::Fft(Box::new(FftState {
            pending: Vec::with_capacity(fft.input_frames_max()),
            output: vec![0.0; fft.output_frames_max()],
            to_skip: fft.output_delay(),
            block_ms: block * 1_000 / in_rate,
            fft,
        })))
    }

    /// How long an input block lasts, in milliseconds: no output comes
    /// before a block is full. 0 when no resampling is needed.
    pub(crate) fn block_ms(&self) -> u32 {
        match self {
            Self::Passthrough => 0,
            Self::Fft(state) => state.block_ms,
        }
    }

    /// Resamples `input` and appends the 16 kHz samples ready to `out`. Up
    /// to one block of input stays buffered for the next call.
    pub(crate) fn process(
        &mut self,
        input: &[f32],
        out: &mut Vec<f32>,
    ) -> Result<(), CaptureError> {
        match self {
            Self::Passthrough => {
                out.extend_from_slice(input);
                Ok(())
            }
            Self::Fft(state) => state.process(input, out),
        }
    }
}

impl FftState {
    fn process(&mut self, mut input: &[f32], out: &mut Vec<f32>) -> Result<(), CaptureError> {
        let failed = |error: &dyn std::fmt::Display| CaptureError::Backend {
            reason: format!("resampling failed: {error}"),
        };
        while !input.is_empty() {
            let needed = self.fft.input_frames_next();
            let take = (needed - self.pending.len()).min(input.len());
            self.pending.extend_from_slice(&input[..take]);
            input = &input[take..];
            if self.pending.len() < needed {
                break;
            }
            let output_len = self.output.len();
            let block_in =
                InterleavedSlice::new(&self.pending, 1, needed).map_err(|e| failed(&e))?;
            let mut block_out = InterleavedSlice::new_mut(&mut self.output, 1, output_len)
                .map_err(|e| failed(&e))?;
            let (_, written) = self
                .fft
                .process_into_buffer(&block_in, &mut block_out, None)
                .map_err(|e| failed(&e))?;
            let skip = self.to_skip.min(written);
            self.to_skip -= skip;
            out.extend_from_slice(&self.output[skip..written]);
            self.pending.clear();
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test signals: small counts and samples in [-1, 1]"
)]
mod tests {
    use std::f64::consts::PI;

    use super::*;

    fn sine(freq: f64, rate: u32, len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| (2.0 * PI * freq * i as f64 / f64::from(rate)).sin() as f32)
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    /// Feeds blocks of uneven sizes, as a real device does.
    fn run(resampler: &mut Resampler, input: &[f32]) -> Vec<f32> {
        let mut out = Vec::new();
        let mut start = 0;
        let mut size = 7;
        while start < input.len() {
            let end = (start + size).min(input.len());
            resampler.process(&input[start..end], &mut out).unwrap();
            start = end;
            size = size * 3 % 1013 + 1;
        }
        out
    }

    #[test]
    fn blocks_are_whole_fft_blocks_of_about_10_ms() {
        assert_eq!(block_frames(48_000), 480);
        assert_eq!(block_frames(44_100), 441);
        assert_eq!(block_frames(22_050), 441);
        assert_eq!(block_frames(8_000), 80);
    }

    #[test]
    fn sixteen_khz_passes_through_unchanged() {
        let input = sine(440.0, 16_000, 1_000);
        let mut resampler = Resampler::new(16_000).unwrap();
        assert!(matches!(resampler, Resampler::Passthrough));
        assert_eq!(run(&mut resampler, &input), input);
    }

    #[test]
    fn one_second_gives_one_second_at_16_khz() {
        for rate in [48_000, 44_100, 32_000, 22_050, 8_000] {
            let mut resampler = Resampler::new(rate).unwrap();
            let Resampler::Fft(state) = &resampler else {
                panic!("{rate} Hz needs resampling");
            };
            // What stays inside: the last, incomplete block and the delay.
            let block_out = state.fft.input_frames_next() * 16_000 / rate as usize;
            let kept = block_out + state.fft.output_delay();
            let out = run(&mut resampler, &vec![0.0; rate as usize]);
            assert!(
                (16_000 - kept..=16_000).contains(&out.len()),
                "{rate} Hz: {} samples, {kept} kept",
                out.len()
            );
        }
    }

    #[test]
    fn a_tone_keeps_its_frequency_and_amplitude() {
        for rate in [48_000, 44_100, 22_050] {
            let mut resampler = Resampler::new(rate).unwrap();
            let out = run(&mut resampler, &sine(1_000.0, rate, rate as usize));
            let useful = &out[400..out.len() - 400];
            // A 1 kHz sine crosses zero 2,000 times a second.
            let crossings = useful
                .windows(2)
                .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
                .count();
            let expected = 2_000 * useful.len() / 16_000;
            assert!(
                crossings.abs_diff(expected) <= 2,
                "{rate} Hz: {crossings} zero crossings, {expected} expected"
            );
            let amplitude = rms(useful);
            assert!(
                (amplitude - 0.5_f32.sqrt()).abs() < 0.01,
                "{rate} Hz: RMS {amplitude}"
            );
        }
    }

    #[test]
    fn frequencies_above_8_khz_are_removed() {
        let mut resampler = Resampler::new(48_000).unwrap();
        let out = run(&mut resampler, &sine(12_000.0, 48_000, 48_000));
        let attenuation_db = 20.0 * (rms(&out[400..]) / 0.5_f32.sqrt()).log10();
        assert!(attenuation_db < -60.0, "attenuation {attenuation_db} dB");
    }

    #[test]
    fn the_delay_is_removed() {
        let mut input = vec![0.0_f32; 48_000];
        input[30_000] = 1.0;
        let mut resampler = Resampler::new(48_000).unwrap();
        let out = run(&mut resampler, &input);
        let peak = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        assert_eq!(peak, 10_000);
    }
}
