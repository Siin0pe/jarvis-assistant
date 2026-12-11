//! The listening thread's settings, from the numbers table of `docs/rules/numbers.md`
//! and the ADRs it cites: read by the thread, the parts that open its
//! models and their tests.

use std::time::Duration;

use crate::capture::CaptureSettings;
use crate::silero::SileroVadSettings;
use crate::speech::SpeechDetectorSettings;

/// How often the thread reads the microphone: one speech detection frame,
/// [`FRAME_SAMPLES`](crate::FRAME_SAMPLES) at [`SAMPLE_RATE`](crate::SAMPLE_RATE).
pub(super) const READ_EVERY: Duration = Duration::from_millis(32);

/// Audio the capture ring holds while the thread is busy (a transcription,
/// JAR-96): past it, the newest audio is dropped and counted.
///
/// 4 s, proposed (JAR-164): the thread decodes Nemotron's 1.12 s chunks
/// itself, and under load, with the voice speaking on the other cores, it
/// fell behind by up to 4.6 s. With 1 s (JAR-110), the recette of the
/// whole chain lost 27 to 47 s of microphone audio in 20 min of requests,
/// up to 3.6 s at once; with 4 s, 1.7 s, 0.77 s at most
/// (`docs/research/voice-chain-synthetic.md`). 256 KB of samples.
pub(super) const CAPTURE_BUFFER: Duration = Duration::from_secs(4);

/// Nemotron's chunk (`nemotron-3.5-asr-streaming-1120ms-int8`): the audio
/// one decoding step of the listening thread reads.
#[cfg(test)]
const RECOGNIZER_CHUNK: Duration = Duration::from_millis(1_120);

/// Audio kept before a detected start (ADR-0033).
pub(super) const PRE_SPEECH: Duration = Duration::from_millis(1_200);

/// How long the echo canceller runs after the last sample Jarvis played:
/// 1.1 s, proposed in ADR-0036 (AEC3's delay reach and a living room's
/// reverberation, `docs/rules/numbers.md`'s table).
pub(super) const ECHO_TAIL: Duration = Duration::from_millis(1_100);

/// Silero VAD's settings (ADR-0033, the bench of JAR-84): the detector's,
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

    /// Under load, a chunk took about a second of CPU to decode, and the
    /// recette saw the thread fall up to 4.6 s behind: the ring holds
    /// three chunks decoded late, where 1 s did not hold one (JAR-164).
    #[test]
    fn the_ring_holds_three_chunks_the_recognizer_decodes_late() {
        assert!(CAPTURE_BUFFER >= 3 * RECOGNIZER_CHUNK);
    }

    #[test]
    fn the_detector_settings_are_valid() {
        vad_settings().check().unwrap();
    }
}
