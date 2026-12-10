//! Signals the voice's tests measure: a sine and its level.

use std::f64::consts::PI;

/// `len` samples of a sine at `freq`, at `rate` samples a second.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test signals: small counts and samples in [-1, 1]"
)]
pub(crate) fn sine(freq: f64, rate: u32, len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| (2.0 * PI * freq * i as f64 / f64::from(rate)).sin() as f32)
        .collect()
}

/// The root mean square of `samples`.
#[expect(
    clippy::cast_precision_loss,
    reason = "test signals: small counts and samples in [-1, 1]"
)]
pub(crate) fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32).sqrt()
}
