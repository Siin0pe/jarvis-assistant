//! The listening thread's settings, from the numbers table of `docs/rules/numbers.md`
//! and the ADRs it cites: read by the thread, the parts that open its
//! models and their tests.

use std::time::Duration;

use crate::capture::CaptureSettings;
use crate::silero::SileroVadSettings;
use crate::speech::SpeechDetectorSettings;
use crate::stt::EndpointSettings;

/// How often the thread reads the microphone: one speech detection frame,
/// [`FRAME_SAMPLES`](crate::FRAME_SAMPLES) at [`SAMPLE_RATE`](crate::SAMPLE_RATE).
pub(super) const READ_EVERY: Duration = Duration::from_millis(32);

/// Audio the capture ring holds while the thread is busy (a transcription):
/// past it, the newest audio is dropped and counted.
///
/// 4 s, proposed: the thread decodes Nemotron's 1.12 s chunks
/// itself, and under load, with the voice speaking on the other cores, it
/// falls behind by up to 4.6 s. On 20 min of requests through the whole
/// chain, a 1 s ring loses 27 to 47 s of microphone audio, up to 3.6 s at
/// once; a 4 s ring loses 1.7 s, 0.77 s at most
/// (`docs/research/voice-chain-synthetic.md`). 256 KB of samples.
pub(super) const CAPTURE_BUFFER: Duration = Duration::from_secs(4);

/// Nemotron's chunk (`nemotron-3.5-asr-streaming-1120ms-int8`): the audio
/// one decoding step of the listening thread reads.
const RECOGNIZER_CHUNK: Duration = Duration::from_millis(1_120);

/// The ring holds three chunks the recognizer decodes late under load.
const _: () = assert!(CAPTURE_BUFFER.as_millis() >= 3 * RECOGNIZER_CHUNK.as_millis());

/// Audio kept before a detected start (ADR-0033).
pub(super) const PRE_SPEECH: Duration = Duration::from_millis(1_200);

/// How long the echo canceller runs after the last sample Jarvis played:
/// 1.1 s, proposed in ADR-0036 (AEC3's delay reach and a living room's
/// reverberation, `docs/rules/numbers.md`'s table).
pub(super) const ECHO_TAIL: Duration = Duration::from_millis(1_100);

/// Silero VAD's settings (ADR-0033, from the speech detection bench): the detector's,
/// and the delays the end of an utterance accounts for.
pub(super) fn vad_settings() -> SileroVadSettings {
    SileroVadSettings {
        threshold: 0.5,
        min_silence: Duration::from_millis(500),
        min_speech: Duration::from_millis(250),
        max_speech: Duration::from_secs(20),
        threads: 1,
    }
}

/// The detector's history holds the longest utterance read back: the
/// audio before it, the longest speech, the silence that ends it, and the
/// audio read since, at most the capture ring after a busy moment. So an
/// utterance is always read back whole.
pub(super) fn detector_settings() -> SpeechDetectorSettings {
    let vad = vad_settings();
    SpeechDetectorSettings {
        history: PRE_SPEECH + vad.max_speech + vad.min_silence + CAPTURE_BUFFER,
        pre_speech: PRE_SPEECH,
    }
}

/// The microphone's settings: `device`, or the system's default.
pub(super) fn capture_settings(device: Option<String>) -> CaptureSettings {
    CaptureSettings {
        device,
        buffer: CAPTURE_BUFFER,
    }
}

/// How long after the last speech the endpointer has ended or dropped the
/// utterance: the longer of its two silences, the detector's own delay, and
/// one more frame. Derived from the same numbers the endpointer validates;
/// saturating so a duration past what a `usize` counts stays a value rather
/// than a panic (the endpointer has already refused those settings).
pub(super) fn quiet_limit(settings: &EndpointSettings) -> Duration {
    settings
        .silence_without_text
        .max(settings.end_silence.saturating_add(settings.detector_start))
        .saturating_add(settings.detector_silence)
        .saturating_add(READ_EVERY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thread_reads_once_a_frame() {
        assert_eq!(
            READ_EVERY.as_micros(),
            crate::vad::FRAME_SAMPLES as u128 * 1_000_000 / u128::from(crate::vad::SAMPLE_RATE)
        );
    }

    #[test]
    fn the_history_holds_the_longest_utterance_and_what_was_read_after_it() {
        let settings = detector_settings();
        assert_eq!(
            settings.history,
            Duration::from_millis(1_200 + 20_000 + 500 + 4_000)
        );
    }

    #[test]
    fn the_detector_settings_are_valid() {
        vad_settings().check().unwrap();
    }
}
