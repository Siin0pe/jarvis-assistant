//! Speech with noise under it, at a given signal-to-noise ratio.

use crate::wav::SAMPLE_RATE;

/// Adds `noise` (looped to the speech's length) under `speech`, scaled so
/// that the speech's power over its utterances is `snr_db` above the
/// noise's power. Samples are clipped to `[-1, 1]`.
///
/// The speech power is measured over `utterances` (`(start, end)` in
/// seconds) only, so the silences between them do not lower it. Returns the
/// speech unchanged when the noise or the utterances are silent.
#[must_use]
pub fn mix(speech: &[f32], noise: &[f32], utterances: &[(f64, f64)], snr_db: f64) -> Vec<f32> {
    let speech_power = power(utterances.iter().flat_map(|&(start, end)| {
        let range = index(start).min(speech.len())..index(end).min(speech.len());
        speech[range].iter().copied()
    }));
    let noise_power = power(noise.iter().copied());
    if noise.is_empty() || noise_power <= 0.0 || speech_power <= 0.0 {
        return speech.to_vec();
    }
    let gain = (speech_power / noise_power / 10f64.powf(snr_db / 10.0)).sqrt();
    speech
        .iter()
        .zip(noise.iter().cycle())
        .map(|(&s, &n)| {
            #[allow(clippy::cast_possible_truncation, reason = "a sample in [-1, 1]")]
            let mixed = (f64::from(s) + gain * f64::from(n)) as f32;
            mixed.clamp(-1.0, 1.0)
        })
        .collect()
}

/// Sample index of `seconds`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a time within a recording, at least 0"
)]
fn index(seconds: f64) -> usize {
    (seconds.max(0.0) * f64::from(SAMPLE_RATE)).round() as usize
}

/// Mean square of the samples; 0 when there are none.
#[allow(
    clippy::cast_precision_loss,
    reason = "sample counts stay far below 2^52"
)]
fn power(samples: impl Iterator<Item = f32>) -> f64 {
    let (sum, count) = samples.fold((0.0, 0usize), |(sum, count), s| {
        (sum + f64::from(s) * f64::from(s), count + 1)
    });
    if count == 0 { 0.0 } else { sum / count as f64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_scaled_to_the_ratio_over_the_utterances() {
        // 1 s of silence, then 1 s of speech at amplitude 0.5.
        let mut speech = vec![0.0; 16_000];
        speech.extend(std::iter::repeat_n(0.5, 16_000));
        // Noise of power 0.01, shorter than the speech: looped.
        let noise: Vec<f32> = [0.1, -0.1].repeat(4_000);
        let mixed = mix(&speech, &noise, &[(1.0, 2.0)], 10.0);
        assert_eq!(mixed.len(), speech.len());
        // Speech power 0.25 over its utterance, 10 dB above: noise 0.025.
        let added: Vec<f32> = mixed[..16_000].to_vec();
        let noise_power = power(added.iter().copied());
        assert!((noise_power - 0.025).abs() < 1e-6, "{noise_power}");
    }

    #[test]
    fn mixed_samples_are_clipped() {
        let mixed = mix(&[0.9; 100], &[1.0; 10], &[(0.0, 1.0)], -20.0);
        assert!(mixed.iter().all(|&s| s <= 1.0));
    }

    #[test]
    fn silent_noise_leaves_the_speech() {
        let speech = [0.5; 100];
        assert_eq!(mix(&speech, &[0.0; 10], &[(0.0, 1.0)], 10.0), speech);
        assert_eq!(mix(&speech, &[], &[(0.0, 1.0)], 10.0), speech);
    }
}
