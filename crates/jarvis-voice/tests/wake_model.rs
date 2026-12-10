//! The wake word on files: openWakeWord's three models through ONNX
//! Runtime, alone and behind Silero VAD as Jarvis runs them at rest. « Jarvis »
//! wakes it; close words (« Gervais », « Travis ») do not (JAR-94).
//!
//! Ignored by default, and left out of CI's run of the ignored tests until
//! the « Jarvis » classifier is published in `models.lock` (JAR-90): it is
//! trained on the human's machine. They run on the bench machine:
//!
//! ```text
//! ORT_DYLIB_PATH=<libonnxruntime.so, 1.31 or later> \
//! JARVIS_TEST_WAKE_MODELS=<models>  # holds jarvis-wakeword-features/ and jarvis-wakeword/
//! JARVIS_TEST_WAKE_CLIPS=<folder>   # positive-jarvis.wav, negative-*.wav, 16 kHz mono
//! JARVIS_TEST_SILERO_VAD=<silero_vad.onnx> \
//!     cargo nextest run -p jarvis-voice --run-ignored only -E 'binary(wake_model)'
//! ```

#![expect(clippy::unwrap_used, reason = "the helpers of an integration test")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use jarvis_voice::{
    OpenWakeWord, SharedSensitivity, SileroVad, SpeechDetector, SpeechDetectorSettings,
    WakeListener, WakeModel, WakeSensitivity, WakeWordFiles,
};

#[path = "support/audio.rs"]
mod audio;
#[path = "support/silero.rs"]
mod silero;

fn path_from(variable: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| panic!("set {variable}"), PathBuf::from)
}

fn model() -> OpenWakeWord {
    let files = WakeWordFiles::in_models(&path_from("JARVIS_TEST_WAKE_MODELS"));
    OpenWakeWord::open(&files).unwrap()
}

/// The clips of the folder: (name, positive, audio).
fn clips() -> Vec<(String, bool, Vec<f32>)> {
    let dir = path_from("JARVIS_TEST_WAKE_CLIPS");
    let mut clips: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "wav"))
        .map(|path| {
            let name = file_name(&path);
            (
                name.clone(),
                name.starts_with("positive"),
                audio::recording(&path),
            )
        })
        .collect();
    clips.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(clips.iter().any(|clip| clip.1), "a positive clip");
    assert!(clips.iter().any(|clip| !clip.1), "a negative clip");
    clips
}

/// 78, a score of 0.498 for a classifier alone: about the 0.5 the test
/// classifier was trained and checked with, not the app's default.
fn trained_sensitivity() -> WakeSensitivity {
    WakeSensitivity::new(78)
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

/// `clip` between quiet room noise: `before` and 1 s after.
fn in_room(clip: &[f32], before: Duration) -> Vec<f32> {
    let samples = |d: Duration| usize::try_from(d.as_millis() * 16).unwrap();
    let mut audio = audio::noise(samples(before), 0.001);
    audio.extend_from_slice(clip);
    audio.extend(audio::noise(samples(Duration::from_secs(1)), 0.001));
    audio
}

#[test]
#[ignore = "needs ONNX Runtime, the wake word models and clips"]
fn jarvis_scores_above_the_threshold_close_words_below() {
    let sensitivity = trained_sensitivity();
    for (name, positive, clip) in clips() {
        let mut model = model();
        // Enough before the word for 16 embeddings, as the classifier was
        // trained on full windows ending with the word.
        let audio = in_room(&clip, Duration::from_millis(1_500));
        let mut scores = Vec::new();
        for block in audio.chunks(1_600) {
            model.score(block, &mut scores).unwrap();
        }
        let best = scores.iter().copied().fold(0.0_f32, f32::max);
        println!("{name}: best score {best:.3} over {} steps", scores.len());
        assert_eq!(
            sensitivity.wakes(model.stage(), best),
            positive,
            "{name}: best score {best}"
        );
    }
}

#[test]
#[ignore = "needs ONNX Runtime, the wake word models, clips and Silero VAD"]
fn the_chain_at_rest_wakes_on_jarvis_only() {
    for (name, positive, clip) in clips() {
        let vad = SileroVad::open(
            &path_from("JARVIS_TEST_SILERO_VAD"),
            &silero::vad_settings(),
        )
        .unwrap();
        // ADR-0033's `pre_speech`: the wake word hears it from each start.
        let settings = SpeechDetectorSettings {
            pre_speech: Duration::from_millis(1_200),
            ..silero::detector_settings()
        };
        let mut detector = SpeechDetector::new(vad, &settings).unwrap();
        let sensitivity = SharedSensitivity::new(trained_sensitivity());
        let mut listener = WakeListener::new(model(), sensitivity);

        let audio = in_room(&clip, Duration::from_secs(2));
        let mut events = Vec::new();
        let mut woken = Vec::new();
        for block in audio.chunks(1_600) {
            events.clear();
            detector.push(block, &mut events);
            woken.extend(listener.hear(&events, detector.history()).unwrap());
        }
        events.clear();
        events.extend(detector.finish());
        woken.extend(listener.hear(&events, detector.history()).unwrap());

        println!("{name}: {woken:?}");
        assert_eq!(woken.len(), usize::from(positive), "{name}: {woken:?}");
        if let Some(wake) = woken.first() {
            // Placed after the word starts, and before the room noise after
            // it ends.
            let start: u64 = 2 * 16_000;
            let end = start + clip.len() as u64 + 16_000;
            assert!((start..=end).contains(&wake.at), "{name}: at {}", wake.at);
        }
    }
}
