//! The speech detection port: a model that says, frame by frame, whether
//! someone is speaking (spec §6.1).
//!
//! [`SpeechDetector`](crate::SpeechDetector) cuts the microphone's audio in
//! frames, keeps the last seconds and turns the model's answers into
//! [`SpeechEvent`](crate::SpeechEvent)s. Silero VAD is the model
//! ([`SileroVad`](crate::SileroVad)): v6.3, chosen over the spec's v5 by
//! the bench (ADR-0033), which also sets its settings.

use std::time::Duration;

/// Sample rate of the audio the voice chain works on: 16 kHz mono, `f32` in
/// `[-1, 1]`.
pub const SAMPLE_RATE: u32 = 16_000;

/// Samples in one frame: 32 ms at [`SAMPLE_RATE`], the window Silero VAD (v5
/// and v6) takes at 16 kHz (Silero VAD's README) and the frame of spec §6.1.
pub const FRAME_SAMPLES: usize = 512;

/// One frame of audio at [`SAMPLE_RATE`].
pub type Frame = [f32; FRAME_SAMPLES];

/// A speech detection model, fed one [`Frame`] at a time.
///
/// The implementation applies its own hysteresis: a higher threshold to
/// start speech than to keep it, a shortest speech and the silence that
/// ends it. So one loud frame does not start speech, and a short pause does
/// not end it.
pub trait Vad: Send {
    /// Reads the next frame, and says whether speech is going on once it is
    /// read, hysteresis applied.
    fn detect(&mut self, frame: &Frame) -> bool;

    /// Forgets the audio read so far: the next frame starts a new stream.
    fn reset(&mut self);
}

/// A boxed model, as the voice service holds the one it opened.
impl<V: Vad + ?Sized> Vad for Box<V> {
    fn detect(&mut self, frame: &Frame) -> bool {
        (**self).detect(frame)
    }

    fn reset(&mut self) {
        (**self).reset();
    }
}

/// Samples in `duration` at `rate`, rounded down; `None` past `usize`.
pub(crate) fn samples_in(duration: Duration, rate: u32) -> Option<usize> {
    usize::try_from(duration.as_micros() * u128::from(rate) / 1_000_000).ok()
}

#[cfg(test)]
mod tests {
    use super::{Duration, FRAME_SAMPLES, Frame, SAMPLE_RATE, samples_in};

    #[test]
    fn a_frame_is_32_ms_at_16_khz() {
        assert_eq!(
            FRAME_SAMPLES as u64 * 1_000 / u64::from(SAMPLE_RATE),
            32,
            "one frame is 32 ms"
        );
        assert_eq!(std::mem::size_of::<Frame>(), FRAME_SAMPLES * 4);
    }

    #[test]
    fn samples_in_rounds_down_to_whole_samples() {
        // 1 µs is 0.016 sample at 16 kHz; 32 ms is 512.
        assert_eq!(samples_in(Duration::from_micros(1), SAMPLE_RATE), Some(0));
        assert_eq!(
            samples_in(Duration::from_millis(32), SAMPLE_RATE),
            Some(FRAME_SAMPLES)
        );
        assert_eq!(
            samples_in(Duration::from_micros(1_562), SAMPLE_RATE),
            Some(24),
            "24.992 samples round down"
        );
        assert_eq!(samples_in(Duration::ZERO, SAMPLE_RATE), Some(0));
    }

    #[test]
    fn samples_in_is_none_past_what_a_usize_counts() {
        assert_eq!(samples_in(Duration::MAX, SAMPLE_RATE), None);
    }
}
