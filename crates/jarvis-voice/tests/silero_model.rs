//! Silero VAD v5 through the linked sherpa-onnx, on a real recording.
//!
//! Ignored by default: it needs the model and the recording, which CI
//! downloads and checks by SHA-256 (`.github/scripts/sherpa-onnx.mjs`).
//! Locally:
//!
//! ```text
//! node .github/scripts/sherpa-onnx.mjs <folder>   # prints the variables to set
//! cargo nextest run -p jarvis-voice --run-ignored only
//! ```

use std::path::PathBuf;
use std::time::Duration;

use jarvis_voice::{SAMPLE_RATE, SileroVad, SileroVadSettings, SpeechSegment};

fn path_from(variable: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| panic!("set {variable}"), PathBuf::from)
}

/// sherpa-onnx's defaults for Silero VAD (`silero-vad-model-config.h`): the
/// test checks the build and the model, the bench (JAR-84) chooses values.
fn settings() -> SileroVadSettings {
    SileroVadSettings {
        threshold: 0.5,
        min_silence: Duration::from_millis(500),
        min_speech: Duration::from_millis(250),
        max_speech: Duration::from_secs(20),
        threads: 1,
    }
}

#[allow(clippy::expect_used, reason = "test helper")]
fn open() -> SileroVad {
    SileroVad::open(&path_from("JARVIS_TEST_SILERO_VAD"), &settings()).expect("Silero VAD v5 loads")
}

fn segments(vad: &mut SileroVad, samples: &[f32]) -> Vec<SpeechSegment> {
    let mut found = Vec::new();
    // In windows of 100 ms, as a microphone would give them.
    for chunk in samples.chunks(1_600) {
        vad.accept(chunk);
        while let Some(segment) = vad.next_segment() {
            found.push(segment);
        }
    }
    vad.flush();
    while let Some(segment) = vad.next_segment() {
        found.push(segment);
    }
    found
}

/// Speech of `test_silero_vad.wav` (sherpa-onnx's `asr-models` release, 60 s),
/// start and end in seconds, as Silero VAD v5 finds it with [`settings`] on
/// Linux (JAR-81).
const EXPECTED: [(f64, f64); 8] = [
    (0.06, 2.19),
    (2.65, 6.99),
    (9.37, 19.69),
    (20.35, 38.99),
    (39.87, 44.68),
    (45.05, 46.99),
    (48.86, 50.09),
    (51.07, 60.00),
];

/// Three windows of 32 ms: ONNX Runtime's builds for each system may round
/// a probability differently near the threshold.
const TOLERANCE_S: f64 = 0.1;

#[test]
#[ignore = "needs Silero VAD v5 and a recording: set JARVIS_TEST_SILERO_VAD and JARVIS_TEST_SPEECH_WAV"]
fn silence_has_no_speech() {
    let mut vad = open();
    let silence = vec![0.0_f32; 3 * SAMPLE_RATE as usize];
    assert_eq!(segments(&mut vad, &silence), Vec::new());
    assert!(!vad.is_speech());
}

#[test]
#[ignore = "needs Silero VAD v5 and a recording: set JARVIS_TEST_SILERO_VAD and JARVIS_TEST_SPEECH_WAV"]
fn recording_has_its_speech_segments() {
    let wave = sherpa_onnx::Wave::read(
        path_from("JARVIS_TEST_SPEECH_WAV")
            .to_str()
            .expect("UTF-8 path"),
    )
    .expect("the recording reads");
    assert_eq!(wave.sample_rate(), SAMPLE_RATE.cast_signed());
    let found: Vec<(f64, f64)> = segments(&mut open(), wave.samples())
        .iter()
        .map(|segment| {
            let seconds = |samples: u32| f64::from(samples) / f64::from(SAMPLE_RATE);
            let start = seconds(u32::try_from(segment.start).expect("a start in the recording"));
            let length =
                seconds(u32::try_from(segment.samples.len()).expect("a length in the recording"));
            (start, start + length)
        })
        .collect();
    assert_eq!(found.len(), EXPECTED.len(), "segments found: {found:?}");
    for (&(start, end), (expected_start, expected_end)) in found.iter().zip(EXPECTED) {
        assert!(
            (start - expected_start).abs() <= TOLERANCE_S
                && (end - expected_end).abs() <= TOLERANCE_S,
            "segments found: {found:?}"
        );
    }
}
