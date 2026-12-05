//! Silero VAD v5 through the linked sherpa-onnx and the speech detector, on
//! replayed audio: a real recording, noise and silence.
//!
//! Ignored by default: they need the model and the recording, which CI
//! downloads and checks by SHA-256 (`.github/scripts/sherpa-onnx.mjs`).
//! Locally:
//!
//! ```text
//! node .github/scripts/sherpa-onnx.mjs <folder>   # prints the variables to set
//! cargo nextest run -p jarvis-voice --run-ignored only
//! ```

use std::path::PathBuf;
use std::time::Duration;

use jarvis_voice::{
    SAMPLE_RATE, SileroVad, SileroVadSettings, SpeechDetector, SpeechDetectorSettings, SpeechEvent,
};

fn path_from(variable: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| panic!("set {variable}"), PathBuf::from)
}

/// sherpa-onnx's defaults for Silero VAD (`silero-vad-model-config.h`): the
/// tests check the build, the model and the detector; the bench (JAR-84)
/// chooses values.
fn vad_settings() -> SileroVadSettings {
    SileroVadSettings {
        threshold: 0.5,
        min_silence: Duration::from_millis(500),
        min_speech: Duration::from_millis(250),
        max_speech: Duration::from_secs(20),
        threads: 1,
    }
}

/// The tests' own values, not the bench's. `pre_speech` covers what
/// sherpa-onnx counts back itself: `min_speech` and two windows (314 ms),
/// plus a margin.
fn detector_settings() -> SpeechDetectorSettings {
    SpeechDetectorSettings {
        history: Duration::from_secs(10),
        pre_speech: Duration::from_millis(500),
    }
}

#[allow(clippy::expect_used, reason = "test helper")]
fn detector() -> SpeechDetector<SileroVad> {
    let vad = SileroVad::open(&path_from("JARVIS_TEST_SILERO_VAD"), &vad_settings())
        .expect("Silero VAD v5 loads");
    SpeechDetector::new(vad, &detector_settings()).expect("valid settings")
}

/// Replays `samples` in blocks of 100 ms, as the microphone gives them,
/// then ends the audio.
fn replay(detector: &mut SpeechDetector<SileroVad>, samples: &[f32]) -> Vec<SpeechEvent> {
    let mut events = Vec::new();
    for block in samples.chunks(1_600) {
        detector.push(block, &mut events);
    }
    events.extend(detector.finish());
    events
}

#[allow(clippy::expect_used, reason = "test helper")]
fn recording() -> Vec<f32> {
    let wave = sherpa_onnx::Wave::read(
        path_from("JARVIS_TEST_SPEECH_WAV")
            .to_str()
            .expect("UTF-8 path"),
    )
    .expect("the recording reads");
    assert_eq!(wave.sample_rate(), SAMPLE_RATE.cast_signed());
    wave.samples().to_vec()
}

#[allow(clippy::expect_used, reason = "test helper")]
fn seconds(samples: u64) -> f64 {
    f64::from(u32::try_from(samples).expect("a position in the recording")) / f64::from(SAMPLE_RATE)
}

fn index(seconds: f64) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a positive time in a short recording"
    )]
    let index = (seconds * f64::from(SAMPLE_RATE)) as usize;
    index
}

/// Speech of `test_silero_vad.wav` (sherpa-onnx's `asr-models` release, 60 s),
/// start and end in seconds, as sherpa-onnx's segments give it with
/// [`vad_settings`] on Linux (JAR-81). sherpa-onnx starts a segment
/// `min_speech` and two windows (314 ms) before it notices speech, and ends it
/// `min_silence` (500 ms) before it notices silence.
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

/// Where the detector notices speech and silence, after the segments above.
const NOTICED_AFTER_START_S: f64 = 0.314;
const NOTICED_AFTER_END_S: f64 = 0.5;

/// Three windows of 32 ms: ONNX Runtime's builds for each system may round
/// a probability differently near the threshold.
const TOLERANCE_S: f64 = 0.1;

#[test]
#[ignore = "needs Silero VAD v5 and a recording: set JARVIS_TEST_SILERO_VAD and JARVIS_TEST_SPEECH_WAV"]
fn silence_starts_no_speech() {
    let mut detector = detector();
    let silence = vec![0.0_f32; 3 * SAMPLE_RATE as usize];
    assert_eq!(replay(&mut detector, &silence), []);
}

/// White noise at -20 dBFS RMS, a fan or a hiss louder than a quiet room,
/// for 10 s: no speech.
#[test]
#[ignore = "needs Silero VAD v5 and a recording: set JARVIS_TEST_SILERO_VAD and JARVIS_TEST_SPEECH_WAV"]
fn noise_starts_no_speech() {
    // A fixed xorshift, so every run hears the same noise.
    let mut state: u32 = 0x9E37_79B9;
    let noise: Vec<f32> = (0..10 * SAMPLE_RATE)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            // Uniform in [-0.173, 0.173]: an RMS of 0.1, -20 dBFS.
            #[expect(clippy::cast_precision_loss, reason = "noise needs no precision")]
            let uniform = state as f32 / u32::MAX as f32;
            (uniform * 2.0 - 1.0) * 0.173
        })
        .collect();
    let mut detector = detector();
    assert_eq!(replay(&mut detector, &noise), []);
}

#[test]
#[ignore = "needs Silero VAD v5 and a recording: set JARVIS_TEST_SILERO_VAD and JARVIS_TEST_SPEECH_WAV"]
fn recording_has_its_speech_starts_and_ends() {
    let samples = recording();
    let events = replay(&mut detector(), &samples);
    let mut found = Vec::new();
    for pair in events.chunks(2) {
        let [
            SpeechEvent::Start { detected_at, .. },
            SpeechEvent::End { at },
        ] = *pair
        else {
            panic!("starts and ends alternate: {events:?}");
        };
        found.push((seconds(detected_at), seconds(at)));
    }
    assert_eq!(found.len(), EXPECTED.len(), "speech found: {found:?}");
    let last = EXPECTED.len() - 1;
    for (i, (&(start, end), (expected_start, expected_end))) in
        found.iter().zip(EXPECTED).enumerate()
    {
        // The last speech runs to the end of the recording: `finish` ends it.
        let noticed_end = if i == last {
            expected_end
        } else {
            expected_end + NOTICED_AFTER_END_S
        };
        assert!(
            (start - (expected_start + NOTICED_AFTER_START_S)).abs() <= TOLERANCE_S
                && (end - noticed_end).abs() <= TOLERANCE_S,
            "speech found: {found:?}"
        );
    }
}

/// The second sentence of the recording, after 0.6 s of quiet room: the
/// utterance read back from the history holds its first sound.
#[test]
#[ignore = "needs Silero VAD v5 and a recording: set JARVIS_TEST_SILERO_VAD and JARVIS_TEST_SPEECH_WAV"]
fn the_beginning_of_a_sentence_is_kept() {
    let samples = recording();
    let clip = &samples[index(2.0)..index(4.4)];
    // The first sound: the first 10 ms block above -40 dBFS RMS, 50 dB over
    // the room before it (-60 to -50 dBFS).
    let onset = clip
        .chunks(160)
        .position(|block| {
            let power = block.iter().map(|x| x * x).sum::<f32>() / 160.0;
            power > 1e-4
        })
        .expect("a sentence in the clip")
        * 160;
    assert!(
        (index(0.6)..index(0.8)).contains(&onset),
        "the sentence starts near 2.65 s: {onset}"
    );

    let mut detector = detector();
    let mut events = Vec::new();
    for block in clip.chunks(1_600) {
        detector.push(block, &mut events);
    }
    let [SpeechEvent::Start { from, detected_at }, ..] = events[..] else {
        panic!("speech starts: {events:?}");
    };
    let from = usize::try_from(from).expect("small");
    assert!(
        from <= onset,
        "the utterance starts at {from}, the sentence at {onset}"
    );
    // Not much more than `pre_speech` of room before it, either.
    assert!(onset - from < index(0.5), "{from} {onset}");
    assert!(usize::try_from(detected_at).expect("small") > onset);

    let history = detector.history();
    let mut utterance = Vec::new();
    history
        .read(from as u64..history.received(), &mut utterance)
        .expect("the utterance is kept");
    assert_eq!(utterance, clip[from..]);
}
