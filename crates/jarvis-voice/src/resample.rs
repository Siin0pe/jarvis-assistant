//! Resampling of mono audio to 16 kHz, with rubato's synchronous FFT
//! resampler (fixed ratio): the microphone's frames (JAR-92) and the speech
//! Jarvis plays, the echo canceller's reference (JAR-103).

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler as _};

use crate::vad::SAMPLE_RATE;

/// Why audio could not be resampled. The reason never holds audio.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub(crate) struct ResampleError(String);

/// Input blocks a second: blocks of about 10 ms of input. With
/// `FixedSync::Both`, rubato rounds a block up to whole FFT blocks (441
/// frames at 44.1 and 22.05 kHz), so no frame waits inside it.
const BLOCKS_PER_SECOND: u32 = 100;

/// Turns mono frames at one rate into 16 kHz mono samples.
pub(crate) enum Resampler {
    /// The input is already at 16 kHz.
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
    /// Output frames still to skip: the resampler's delay, so the first
    /// sample out is the first sample in.
    to_skip: usize,
}

impl Resampler {
    /// A resampler from `in_rate` to 16 kHz.
    pub(crate) fn new(in_rate: u32) -> Result<Self, ResampleError> {
        if in_rate == SAMPLE_RATE {
            return Ok(Self::Passthrough);
        }
        let backend = |error: &dyn std::fmt::Display| {
            ResampleError(format!("no resampler from {in_rate} Hz to 16 kHz: {error}"))
        };
        let fft = Fft::<f32>::new(
            in_rate as usize,
            SAMPLE_RATE as usize,
            (in_rate / BLOCKS_PER_SECOND).max(1) as usize,
            1,
            FixedSync::Both,
        )
        .map_err(|error| backend(&error))?;
        Ok(Self::Fft(Box::new(FftState {
            pending: Vec::with_capacity(fft.input_frames_max()),
            output: vec![0.0; fft.output_frames_max()],
            to_skip: fft.output_delay(),
            fft,
        })))
    }

    /// Input frames per block: no output comes before a block
    /// is full. 0 when no resampling is needed.
    pub(crate) fn block_frames(&self) -> usize {
        match self {
            Self::Passthrough => 0,
            Self::Fft(state) => state.fft.input_frames_next(),
        }
    }

    /// Resamples `input` and appends the 16 kHz samples ready to `out`. Up
    /// to one block of input stays buffered for the next call.
    pub(crate) fn process(
        &mut self,
        input: &[f32],
        out: &mut Vec<f32>,
    ) -> Result<(), ResampleError> {
        match self {
            Self::Passthrough => {
                out.extend_from_slice(input);
                Ok(())
            }
            Self::Fft(state) => state.process(input, out),
        }
    }

    /// Resamples `clip`, a whole stream such as one sentence played, into
    /// `out` (cleared first): as many 16 kHz samples as the clip lasts, its
    /// end included, with nothing of an earlier stream before it. rubato
    /// trims its delay and pushes the frames it holds out with silence
    /// (`process_all_into_buffer`).
    pub(crate) fn resample_clip(
        &mut self,
        clip: &[f32],
        out: &mut Vec<f32>,
    ) -> Result<(), ResampleError> {
        out.clear();
        match self {
            Self::Passthrough => {
                out.extend_from_slice(clip);
                Ok(())
            }
            Self::Fft(state) => state.resample_clip(clip, out),
        }
    }
}

impl FftState {
    fn process(&mut self, mut input: &[f32], out: &mut Vec<f32>) -> Result<(), ResampleError> {
        let failed =
            |error: &dyn std::fmt::Display| ResampleError(format!("resampling failed: {error}"));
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

    fn resample_clip(&mut self, clip: &[f32], out: &mut Vec<f32>) -> Result<(), ResampleError> {
        if clip.is_empty() {
            return Ok(());
        }
        let failed =
            |error: &dyn std::fmt::Display| ResampleError(format!("resampling failed: {error}"));
        self.fft.reset();
        self.pending.clear();
        self.to_skip = self.fft.output_delay();
        out.resize(self.fft.process_all_needed_output_len(clip.len()), 0.0);
        let len = out.len();
        let input = InterleavedSlice::new(clip, 1, clip.len()).map_err(|e| failed(&e))?;
        let mut output =
            InterleavedSlice::new_mut(out.as_mut_slice(), 1, len).map_err(|e| failed(&e))?;
        let (_, written) = self
            .fft
            .process_all_into_buffer(&input, &mut output, clip.len(), None)
            .map_err(|e| failed(&e))?;
        out.truncate(written);
        Ok(())
    }
}

#[cfg(test)]
#[expect(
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
        for (rate, frames) in [(48_000, 480), (44_100, 441), (22_050, 441), (8_000, 80)] {
            assert_eq!(
                Resampler::new(rate).unwrap().block_frames(),
                frames,
                "{rate} Hz"
            );
        }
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
    fn a_clip_comes_out_whole_and_alone() {
        let mut resampler = Resampler::new(22_050).unwrap();
        let tone = sine(440.0, 22_050, 22_050);
        let mut first = Vec::new();
        resampler.resample_clip(&tone, &mut first).unwrap();
        assert_eq!(first.len(), 16_000);
        // The end of the tone, not silence: the frames rubato held came out.
        assert!(
            rms(&first[15_000..15_800]) > 0.5,
            "{}",
            rms(&first[15_000..15_800])
        );
        // The next clip starts afresh: nothing of the first one before it.
        let mut second = Vec::new();
        resampler.resample_clip(&tone, &mut second).unwrap();
        assert_eq!(first, second);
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

    #[test]
    fn a_passthrough_needs_no_block() {
        assert_eq!(Resampler::new(16_000).unwrap().block_frames(), 0);
        assert!(Resampler::new(48_000).unwrap().block_frames() > 0);
    }

    #[test]
    fn an_empty_clip_leaves_nothing_of_the_last_one() {
        let mut resampler = Resampler::new(16_000).unwrap();
        let mut out = Vec::new();
        resampler.resample_clip(&[0.5, 0.5], &mut out).unwrap();
        assert_eq!(out, [0.5, 0.5]);
        resampler.resample_clip(&[], &mut out).unwrap();
        assert!(out.is_empty(), "{out:?}");
    }
}
