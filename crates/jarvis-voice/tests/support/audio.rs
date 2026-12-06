//! Signals for the voice tests and the CPU example: noise, its level, and
//! recordings read from WAV files.
//! Shared through `#[path]`.

#![allow(dead_code, reason = "each file uses a different part of the helpers")]

/// `len` samples of white noise at `rms` (linear, 0.1 is -20 dBFS), always
/// the same: a fixed xorshift.
pub(crate) fn noise(len: usize, rms: f32) -> Vec<f32> {
    // Uniform in [-a, a] has an RMS of a / sqrt(3).
    let amplitude = rms * 3_f32.sqrt();
    let mut state: u32 = 0x9E37_79B9;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            #[expect(clippy::cast_precision_loss, reason = "noise needs no precision")]
            let uniform = state as f32 / u32::MAX as f32;
            (uniform * 2.0 - 1.0) * amplitude
        })
        .collect()
}

/// Root mean square of `x`, linear.
#[expect(clippy::cast_precision_loss, reason = "short test signals")]
pub(crate) fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

/// The samples of a 16 kHz mono WAV file.
///
/// # Panics
///
/// If the file cannot be read or is at another rate.
#[expect(clippy::expect_used, reason = "test helper")]
pub(crate) fn recording(path: &std::path::Path) -> Vec<f32> {
    let wave =
        sherpa_onnx::Wave::read(path.to_str().expect("UTF-8 path")).expect("the recording reads");
    assert_eq!(wave.sample_rate(), jarvis_voice::SAMPLE_RATE.cast_signed());
    wave.samples().to_vec()
}
