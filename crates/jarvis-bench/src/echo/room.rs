//! The path from the loudspeaker to the microphone, simulated: a delay and
//! the reverberation of a room.

use std::time::Duration;

use crate::wav::sample_at;

/// A room between the loudspeaker and the microphone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// From the sample handed to the canceller's reference to its first
    /// echo in the microphone: the output's and the input's buffers, the
    /// listening thread's reads and the flight of sound.
    pub delay: Duration,
    /// Reverberation time: the echo's tail falls by 60 dB in this time.
    pub rt60: Duration,
}

impl Room {
    /// The room's impulse response at 16 kHz: silence for the delay, the
    /// direct sound, then a tail of noise decaying by 60 dB over the
    /// reverberation time, Polack's statistical model of a room (J.-D.
    /// Polack, « Playing billiards in the concert hall », Applied Acoustics
    /// 38, 1993). The tail starts 12 dB below the direct sound. Always the
    /// same response for the same room: the noise is a fixed xorshift.
    #[must_use]
    pub fn impulse_response(&self) -> Vec<f32> {
        let delay = sample_at(self.delay.as_secs_f64());
        let tail = sample_at(self.rt60.as_secs_f64());
        let mut response = vec![0.0; delay + 1 + tail];
        response[delay] = 1.0;
        // -60 dB over the tail: amplitude 10^(-3 n / tail).
        #[expect(
            clippy::cast_precision_loss,
            reason = "a tail of a few seconds of samples"
        )]
        let per_sample = 10f64.powf(-3.0 / tail.max(1) as f64);
        let mut envelope = 0.25_f64; // -12 dB
        let mut state: u32 = 0x2545_F491;
        for sample in &mut response[delay + 1..] {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let uniform = f64::from(state) / f64::from(u32::MAX) * 2.0 - 1.0;
            #[expect(clippy::cast_possible_truncation, reason = "a sample in [-1, 1]")]
            {
                *sample = (uniform * envelope) as f32;
            }
            envelope *= per_sample;
        }
        response
    }

    /// What the microphone hears of `played`: `played` through the room's
    /// impulse response, as long as `played` plus the response.
    #[must_use]
    pub fn echo_of(&self, played: &[f32]) -> Vec<f32> {
        convolve(played, &self.impulse_response())
    }
}

/// Linear convolution, direct form: a few seconds of audio by a response of
/// under a second, in the order of seconds of CPU in release builds. The
/// response is sparse at its start (the delay), which is skipped.
#[must_use]
pub fn convolve(signal: &[f32], response: &[f32]) -> Vec<f32> {
    if signal.is_empty() || response.is_empty() {
        return Vec::new();
    }
    let first = response.iter().position(|&h| h != 0.0).unwrap_or(0);
    let mut out = vec![0.0_f32; signal.len() + response.len() - 1];
    for (offset, &h) in response.iter().enumerate().skip(first) {
        if h == 0.0 {
            continue;
        }
        for (o, &x) in out[offset..].iter_mut().zip(signal) {
            *o += h * x;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Duration, Room, convolve};

    fn room() -> Room {
        Room {
            delay: Duration::from_millis(50),
            rt60: Duration::from_millis(300),
        }
    }

    #[test]
    fn the_response_starts_after_the_delay_and_decays_by_60_db() {
        let response = room().impulse_response();
        assert_eq!(response.len(), 800 + 1 + 4_800);
        assert!(response[..800].iter().all(|&h| h == 0.0));
        assert_eq!(response[800], 1.0);
        let peak = |range: std::ops::Range<usize>| {
            response[range]
                .iter()
                .fold(0.0_f32, |max, h| max.max(h.abs()))
        };
        let early = peak(801..1_201);
        let late = peak(5_201..5_601);
        let fall_db = 20.0 * (late / early).log10();
        // 4,400 samples apart: 55 dB of the 60 dB over 4,800.
        assert!((-60.0..-48.0).contains(&fall_db), "{fall_db} dB");
    }

    #[test]
    fn an_impulse_comes_back_as_the_response() {
        let response = room().impulse_response();
        let mut impulse = vec![0.0; 10];
        impulse[3] = 1.0;
        let echo = convolve(&impulse, &response);
        assert_eq!(echo.len(), 10 + response.len() - 1);
        assert_eq!(echo[3 + 800], 1.0);
        assert_eq!(&echo[3..3 + response.len()], response.as_slice());
    }
}
