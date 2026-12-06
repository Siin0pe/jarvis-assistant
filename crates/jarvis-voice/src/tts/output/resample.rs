//! A sentence resampled to the device's rate with rubato's FFT resampler,
//! as the microphone is: `process_all` takes the whole sentence, flushes
//! its end and trims the resampler's delay.

use std::borrow::Cow;

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler as _};

use super::super::ports::OutputError;

/// Input blocks a second, as the microphone's resampler: about 10 ms.
const BLOCKS_PER_SECOND: u32 = 100;

/// Resamples sentences to `to` hertz, keeping the resampler of the last
/// rate: a voice speaks every sentence at the same rate.
pub(super) struct SentenceResampler {
    to: u32,
    last: Option<(u32, Fft<f32>)>,
}

impl SentenceResampler {
    pub(super) fn new(to: u32) -> Self {
        Self { to, last: None }
    }

    /// `samples` at `from` hertz, at the device's rate: borrowed when the
    /// rates are the same.
    pub(super) fn resample<'a>(
        &mut self,
        samples: &'a [f32],
        from: u32,
    ) -> Result<Cow<'a, [f32]>, OutputError> {
        if from == self.to || samples.is_empty() {
            return Ok(Cow::Borrowed(samples));
        }
        let failed =
            |error: &dyn std::fmt::Display| OutputError::Device(format!("resampling: {error}"));
        if self.last.as_ref().is_none_or(|(rate, _)| *rate != from) {
            let fft = Fft::<f32>::new(
                from as usize,
                self.to as usize,
                (from / BLOCKS_PER_SECOND).max(1) as usize,
                1,
                FixedSync::Both,
            )
            .map_err(|e| failed(&e))?;
            self.last = Some((from, fft));
        }
        let Some((_, fft)) = self.last.as_mut() else {
            return Err(failed(&"no resampler"));
        };
        let input = InterleavedSlice::new(samples, 1, samples.len()).map_err(|e| failed(&e))?;
        let output = fft
            .process_all(&input, samples.len(), None)
            .map_err(|e| failed(&e))?;
        Ok(Cow::Owned(output.take_data()))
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

    #[test]
    fn a_sentence_keeps_its_duration_and_its_level() {
        let mut resampler = SentenceResampler::new(48_000);
        // 1 s of a 440 Hz tone from a 22.05 kHz voice.
        let tone = sine(440.0, 22_050, 22_050);
        let out = resampler.resample(&tone, 22_050).unwrap();
        assert!(out.len().abs_diff(48_000) <= 1, "{}", out.len());
        // Away from the edges, the level of a sine (0.707) is kept.
        let middle = &out[4_800..43_200];
        assert!((rms(middle) - 0.707).abs() < 0.01, "{}", rms(middle));
    }

    #[test]
    fn the_same_rate_is_not_copied() {
        let mut resampler = SentenceResampler::new(16_000);
        let samples = vec![0.25; 160];
        assert!(matches!(
            resampler.resample(&samples, 16_000).unwrap(),
            Cow::Borrowed(_)
        ));
    }
}
