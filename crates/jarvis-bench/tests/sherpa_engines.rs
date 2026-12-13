//! The real engines on the CI corpus, unpaced.
//!
//! Ignored by default: they need the models of the manifest, downloaded
//! with `jarvis-models` into a folder named by `JARVIS_BENCH_MODELS`
//! (`~/.local/share/jarvis-bench/models` on the bench machine):
//!
//! ```text
//! JARVIS_BENCH_MODELS=~/.local/share/jarvis-bench/models \
//!     cargo nextest run -p jarvis-bench --run-ignored only
//! ```

use std::path::{Path, PathBuf};
use std::time::Duration;

use jarvis_bench::Replayer;
use jarvis_bench::corpus::{self, Recording};
use jarvis_bench::engines::Streaming;
use jarvis_bench::engines::offline::{OfflineKind, OfflineModel};
use jarvis_bench::engines::window::{DetectorGate, SlidingWindow};
use jarvis_bench::metrics::Summary;
use jarvis_bench::metrics::normalize::Lang;
use jarvis_bench::replay::{EngineInfo, ManualClock, Pace, Recognizer};
use jarvis_voice::{
    SileroVad, SileroVadSettings, SpeechDetector, SpeechDetectorSettings, TransducerSettings,
};

const CI_CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/corpus/ci");

fn models() -> PathBuf {
    std::env::var_os("JARVIS_BENCH_MODELS")
        .map_or_else(|| panic!("set JARVIS_BENCH_MODELS"), PathBuf::from)
}

#[expect(clippy::unwrap_used, reason = "test helper")]
fn french() -> Vec<Recording> {
    corpus::load(Path::new(CI_CORPUS))
        .unwrap()
        .into_iter()
        .filter(|r| r.lang == Lang::Fr)
        .collect()
}

/// Word error rate and final texts per utterance of `engine` on `recordings`.
#[expect(clippy::unwrap_used, reason = "test helper")]
fn measure(engine: &mut dyn Recognizer, recordings: &[Recording]) -> Summary {
    let replayer = Replayer::new(Duration::from_millis(20), Pace::Unpaced).unwrap();
    let results = jarvis_bench::run(recordings, engine, &replayer, &ManualClock::new()).unwrap();
    Summary::of(&results)
}

#[test]
#[ignore = "needs the Zipformer model (JARVIS_BENCH_MODELS)"]
fn the_streaming_transducer_transcribes_french() {
    let settings = TransducerSettings {
        threads: 2,
        end_silence: Duration::from_millis(800),
        max_utterance: Duration::from_secs(20),
        silence_without_text: Duration::from_millis(2_400),
        lang: None,
        replay_after_text: Duration::from_secs(1),
        replay_without_text: Duration::ZERO,
        name_boost: false,
    };
    let mut engine =
        Streaming::open(&models().join("zipformer-streaming-fr-int8"), &settings).unwrap();
    let recordings = french();
    let summary = measure(&mut engine, &recordings);
    // 33 words: the model hears « Jarvis » as « Jarvi » and a few more.
    assert!(summary.wer_rate < 0.3, "{:?}", summary.wer);
    assert_eq!(summary.early_finals, 0);
    assert!(summary.language.finals >= recordings.len());
}

#[test]
#[ignore = "needs the Canary and Silero VAD models (JARVIS_BENCH_MODELS)"]
fn the_sliding_window_transcribes_french() {
    let models = models();
    let canary = OfflineModel::open(
        &models.join("canary-180m-flash-int8"),
        OfflineKind::Canary { lang: Lang::Fr },
        2,
    )
    .unwrap();
    let silero = SileroVad::open(
        &models.join("silero-vad-v5/silero_vad.onnx"),
        &SileroVadSettings {
            threshold: 0.5,
            min_silence: Duration::from_millis(800),
            min_speech: Duration::from_millis(250),
            max_speech: Duration::from_secs(20),
            threads: 1,
        },
    )
    .unwrap();
    let settings = SpeechDetectorSettings {
        history: Duration::from_secs(22),
        pre_speech: Duration::from_millis(300),
    };
    let vad = DetectorGate::new(SpeechDetector::new(silero, &settings).unwrap());
    let info = EngineInfo {
        name: "window".into(),
        model: "canary".into(),
        version: String::new(),
        threads: 2,
    };
    let mut engine = SlidingWindow::new(canary, vad, 16_000, info).unwrap();
    let summary = measure(&mut engine, &french());
    assert!(summary.wer_rate < 0.3, "{:?}", summary.wer);
    assert_eq!(summary.early_finals, 0);
}
