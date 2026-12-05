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

#[path = "support/audio.rs"]
mod audio;
#[path = "support/silero.rs"]
mod silero;

use audio::{noise, rms};
use jarvis_voice::{SAMPLE_RATE, SileroVad, SpeechDetector, SpeechEvent};
use silero::{detector_settings, vad_settings};

fn path_from(variable: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| panic!("set {variable}"), PathBuf::from)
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

/// Where the detector notices each sentence of `test_silero_vad.wav`
/// (sherpa-onnx's `asr-models` release, 60 s) start and end, in seconds, with
/// [`vad_settings`]. From sherpa-onnx's segments on Linux (JAR-81): it
/// notices speech `min_speech` and two windows (314 ms) after a segment's
/// start, and silence `min_silence` (500 ms) after its end; the last
/// sentence runs to the end of the recording, where `finish` ends it.
const EXPECTED: [(f64, f64); 8] = [
    (0.374, 2.69),
    (2.964, 7.49),
    (9.684, 20.19),
    (20.664, 39.49),
    (40.184, 45.18),
    (45.364, 47.49),
    (49.174, 50.59),
    (51.384, 60.00),
];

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
    let noise = noise(10 * SAMPLE_RATE as usize, 0.1);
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
    for (&(start, end), (expected_start, expected_end)) in found.iter().zip(EXPECTED) {
        assert!(
            (start - expected_start).abs() <= TOLERANCE_S
                && (end - expected_end).abs() <= TOLERANCE_S,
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
        .position(|block| rms(block) > 0.01)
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
    let (start, noticed) = (
        usize::try_from(from).expect("small"),
        usize::try_from(detected_at).expect("small"),
    );
    assert!(
        start <= onset,
        "the utterance starts at {start}, the sentence at {onset}"
    );
    // Not much more than `pre_speech` of room before it, either.
    assert!(onset - start < index(0.5), "{start} {onset}");
    assert!(noticed > onset);

    let history = detector.history();
    let mut utterance = Vec::new();
    history
        .read(from..history.received(), &mut utterance)
        .expect("the utterance is kept");
    assert_eq!(utterance, clip[start..]);
}
