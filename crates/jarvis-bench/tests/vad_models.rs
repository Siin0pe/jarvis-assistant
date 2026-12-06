//! The speech detection bench with real models, on the CI corpus.
//!
//! Ignored: they need the models. Run them with
//! `JARVIS_TEST_SILERO_VAD=…/silero_vad.onnx JARVIS_TEST_TEN_VAD=…/ten-vad.onnx
//! cargo nextest run -p jarvis-bench --run-ignored only -E 'test(/vad/)'`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use jarvis_bench::corpus;
use jarvis_bench::replay::{Pace, SystemClock};
use jarvis_bench::vad::engine::{self, DetectorSettings, Engine};
use jarvis_bench::vad::score::{SpeechCounts, SpeechSummary, score_noise, score_speech};
use jarvis_bench::vad::timeline::detect;

fn settings() -> DetectorSettings {
    DetectorSettings {
        threshold: 0.5,
        min_silence: Duration::from_millis(500),
        min_speech: Duration::from_millis(250),
        max_speech: Duration::from_secs(20),
        threads: 1,
    }
}

fn model(variable: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| panic!("set {variable}"), PathBuf::from)
}

/// Every utterance of the CI corpus is heard, its start within 0.5 s, and
/// white noise at -20 dBFS triggers nothing.
#[allow(clippy::expect_used, reason = "test helper")]
fn hears_the_ci_corpus(engine: Engine, model: &Path) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/ci");
    let recordings = corpus::load(&dir).expect("the CI corpus loads");
    let mut vad = engine::open(engine, model, &settings()).expect("the model loads");
    let clock = SystemClock::start();
    let mut counts = SpeechCounts::default();
    for recording in &recordings {
        let utterances: Vec<(f64, f64)> = recording
            .utterances
            .iter()
            .map(|u| (u.start, u.end))
            .collect();
        let timeline = detect(vad.as_mut(), &recording.samples, Pace::Unpaced, &clock);
        counts.add(score_speech(&recording.name, &timeline, &utterances));
    }
    let summary = SpeechSummary::from(&counts);
    assert_eq!(summary.missed, 0, "{summary:?}");
    assert_eq!(summary.false_triggers, 0, "{summary:?}");
    let start = summary.start_delay.expect("starts heard");
    assert!(start.max < 0.5, "{summary:?}");

    // A fixed pseudo-random noise, uniform in [-0.1, 0.1]: about -20 dBFS.
    let mut state: u32 = 0x1234_5678;
    let noise: Vec<f32> = (0..16_000 * 10)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            #[allow(clippy::cast_precision_loss, reason = "a test value")]
            let unit = (state >> 8) as f32 / (1 << 24) as f32;
            (unit - 0.5) * 0.2
        })
        .collect();
    let noise = score_noise(&detect(vad.as_mut(), &noise, Pace::Unpaced, &clock));
    assert_eq!(noise.triggers, 0, "{noise:?}");
}

#[test]
#[ignore = "needs Silero VAD: set JARVIS_TEST_SILERO_VAD"]
fn silero_vad_hears_the_ci_corpus() {
    hears_the_ci_corpus(Engine::Silero, &model("JARVIS_TEST_SILERO_VAD"));
}

#[test]
#[ignore = "needs TEN VAD: set JARVIS_TEST_TEN_VAD"]
fn ten_vad_hears_the_ci_corpus() {
    hears_the_ci_corpus(Engine::Ten, &model("JARVIS_TEST_TEN_VAD"));
}
