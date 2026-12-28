//! A scene of the bench: the microphone made of Jarvis's echo and a
//! person's voice, the canceller run over it, and the measures.

use std::ops::Range;
use std::time::Duration;

use jarvis_voice::{CancellerSettings, EchoCanceller, EchoReference};

use super::room::Room;

/// Peak of the mixed voice and echo: what is louder is lowered to it.
const HEADROOM: f32 = 0.9;

/// A microphone recording made of Jarvis's echo and a person's voice, and
/// its parts.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    /// What Jarvis played, from the scene's first sample.
    pub played: Vec<f32>,
    /// What the microphone heard: the echo, the voice, a noise floor.
    pub mic: Vec<f32>,
    /// The person's voice alone, where it is in the scene, and the noise
    /// floor: what a perfect canceller gives.
    pub voice: Vec<f32>,
    /// Where the person speaks.
    pub voice_span: Range<usize>,
}

/// How a [`Scene`] is mixed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mixing {
    /// The path from the loudspeaker to the microphone.
    pub room: Room,
    /// Power of the voice over the power of the echo, in dB. The ICASSP
    /// 2021 AEC Challenge mixes its synthetic set between -10 and +10 dB
    /// (Sridhar et al., « ICASSP 2021 Acoustic Echo Cancellation
    /// Challenge », 2021): 0 dB is a loudspeaker as loud as the person.
    pub voice_to_echo_db: f64,
    /// A white noise under everything, in dBFS: the microphone's own noise.
    pub noise_floor_dbfs: f64,
}

impl Scene {
    /// Jarvis plays `played` from the first sample; the person says `voice`
    /// from sample `voice_at`. The scene lasts until both, and the echo's
    /// tail, are over.
    #[must_use]
    pub fn mix(played: &[f32], voice: &[f32], voice_at: usize, mixing: &Mixing) -> Self {
        Self::with_echo(
            played,
            &mixing.room.echo_of(played),
            voice,
            voice_at,
            mixing,
        )
    }

    /// As [`mix`](Self::mix), with the echo of `played` through
    /// `mixing.room` already computed: the convolution is causal, so the
    /// start of a longer echo is the echo of the start, and a bench computes
    /// one echo for all its scenes. The scene lasts as long as `echo`, or
    /// until the voice ends.
    #[must_use]
    pub fn with_echo(
        played: &[f32],
        echo: &[f32],
        voice: &[f32],
        voice_at: usize,
        mixing: &Mixing,
    ) -> Self {
        let echo_power = power(&echo[..played.len().min(echo.len())]);
        let voice_power = power(voice);
        let echo_gain = if echo_power > 0.0 && voice_power > 0.0 {
            (voice_power / echo_power / 10f64.powf(mixing.voice_to_echo_db / 10.0)).sqrt()
        } else {
            1.0
        };
        let len = echo.len().max(voice_at + voice.len());
        #[expect(clippy::cast_possible_truncation, reason = "a gain near 1")]
        let echo_gain = echo_gain as f32;
        let mut voice_part = vec![0.0_f32; len];
        voice_part[voice_at..voice_at + voice.len()].copy_from_slice(voice);
        let mut echo_part: Vec<f32> = echo.iter().map(|&e| e * echo_gain).collect();
        echo_part.resize(len, 0.0);
        // Lowered together under full scale: a clipped microphone is not
        // what this bench measures.
        let peak = voice_part
            .iter()
            .zip(&echo_part)
            .fold(0.0_f32, |max, (v, e)| max.max((v + e).abs()));
        let scale = if peak > HEADROOM {
            HEADROOM / peak
        } else {
            1.0
        };
        let noise = white_noise(len, 10f64.powf(mixing.noise_floor_dbfs / 20.0));
        let alone: Vec<f32> = noise
            .iter()
            .zip(&voice_part)
            .map(|(n, v)| n + v * scale)
            .collect();
        let mic = alone
            .iter()
            .zip(&echo_part)
            .map(|(a, e)| a + e * scale)
            .collect();
        Self {
            played: played.to_vec(),
            mic,
            voice: alone,
            voice_span: voice_at..voice_at + voice.len(),
        }
    }
}

/// Runs the scene's microphone through Jarvis's [`EchoCanceller`], read in
/// blocks of `read` samples as the listening thread reads the capture, with
/// what Jarvis played as the reference. The output is as long as the
/// microphone, less the last samples waiting for a block of 10 ms.
///
/// # Panics
///
/// When `read` is 0.
#[must_use]
pub fn cancel(scene: &Scene, settings: &CancellerSettings, read: usize) -> Vec<f32> {
    assert!(read > 0, "read at least one sample at a time");
    let buffer = Duration::from_secs_f64(crate::wav::seconds(scene.played.len()) + 1.0);
    let Ok((mut reference, reader)) = EchoReference::new(buffer) else {
        unreachable!("a buffer of at least a second is valid");
    };
    // The speaker hands the speech to the output as it starts playing.
    reference.push(&scene.played);
    let mut canceller = EchoCanceller::new(reader, settings);
    let mut out = Vec::with_capacity(scene.mic.len());
    for block in scene.mic.chunks(read) {
        canceller.process(block, &mut out);
    }
    out
}

/// Echo return loss enhancement over `range`, in dB: the power of the
/// microphone over the power of what is left after the canceller (ITU-T
/// G.168). Measure it where only the echo is heard.
#[must_use]
pub fn erle_db(mic: &[f32], out: &[f32], range: Range<usize>) -> f64 {
    level_db(mic, range.clone(), out, range)
}

/// The power of `x` over `range` against the power of `y` over `against`,
/// in dB; each range is cut to its signal's length.
#[must_use]
pub fn level_db(x: &[f32], range: Range<usize>, y: &[f32], against: Range<usize>) -> f64 {
    let x = power(&x[clip(range, x.len())]);
    let y = power(&y[clip(against, y.len())]);
    10.0 * (x / y.max(f64::MIN_POSITIVE)).log10()
}

fn clip(range: Range<usize>, len: usize) -> Range<usize> {
    range.start.min(len)..range.end.min(len)
}

/// Mean square of `samples`; 0 when there are none.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "sample counts stay far below 2^52"
)]
fn power(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .fold(0.0, |sum, s| sum + s)
        / samples.len() as f64
}

/// `len` samples of white noise at `rms`, always the same: a fixed xorshift.
fn white_noise(len: usize, rms: f64) -> Vec<f32> {
    // Uniform in [-a, a] has an RMS of a / sqrt(3).
    let amplitude = rms * 3f64.sqrt();
    let mut state: u32 = 0x9E37_79B9;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let uniform = f64::from(state) / f64::from(u32::MAX) * 2.0 - 1.0;
            #[expect(clippy::cast_possible_truncation, reason = "a sample in [-1, 1]")]
            let sample = (uniform * amplitude) as f32;
            sample
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Duration, Mixing, Room, Scene, erle_db, power};

    #[expect(clippy::cast_precision_loss, reason = "a test signal of a few seconds")]
    fn tone(len: usize) -> Vec<f32> {
        (0..len).map(|i| (i as f32 * 0.05).sin() * 0.3).collect()
    }

    fn mixing(voice_to_echo_db: f64) -> Mixing {
        Mixing {
            room: Room {
                delay: Duration::from_millis(10),
                rt60: Duration::from_millis(50),
            },
            voice_to_echo_db,
            noise_floor_dbfs: -120.0,
        }
    }

    #[test]
    fn the_echo_is_scaled_to_the_voice_to_echo_ratio() {
        let played = tone(16_000);
        let voice = tone(8_000);
        let scene = Scene::mix(&played, &voice, 16_000, &mixing(-6.0));
        // Before the voice: the echo alone.
        let echo = power(&scene.mic[..16_000]);
        let ratio_db = 10.0 * (power(&voice) / echo).log10();
        assert!((ratio_db + 6.0).abs() < 0.5, "{ratio_db} dB");
        assert_eq!(scene.voice_span, 16_000..24_000);
        assert_eq!(scene.mic.len(), scene.voice.len());
    }

    #[test]
    fn the_start_of_a_longer_echo_makes_the_same_scene() {
        let mixing = mixing(0.0);
        let played = tone(20_000);
        let echo = mixing.room.echo_of(&played);
        let voice = tone(4_000);
        let short = Scene::mix(&played[..12_000], &voice, 6_000, &mixing);
        let sliced = Scene::with_echo(&played[..12_000], &echo[..12_000], &voice, 6_000, &mixing);
        assert_eq!(sliced.mic.len(), 12_000);
        assert_eq!(sliced.mic, short.mic[..12_000]);
    }

    #[test]
    fn erle_reads_powers() {
        let mic = vec![0.1_f32; 100];
        let out = vec![0.01_f32; 100];
        assert!((erle_db(&mic, &out, 0..100) - 20.0).abs() < 1e-6);
        // A range past the end is cut to it.
        assert!((erle_db(&mic, &out, 50..500) - 20.0).abs() < 1e-6);
    }
}
