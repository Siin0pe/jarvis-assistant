//! The corpus committed for CI is valid and goes through the bench.

use std::path::Path;
use std::time::Duration;

use jarvis_bench::Replayer;
use jarvis_bench::corpus::{self, Utterance};
use jarvis_bench::fake::ScriptedRecognizer;
use jarvis_bench::metrics::Summary;
use jarvis_bench::metrics::normalize::Lang;
use jarvis_bench::replay::{ManualClock, Pace};
use jarvis_bench::wav::SAMPLE_RATE;

const CI_CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/corpus/ci");

#[test]
#[allow(clippy::cast_precision_loss, reason = "a few seconds of samples")]
fn the_ci_corpus_loads_and_replays_without_error() {
    let recordings = corpus::load(Path::new(CI_CORPUS)).unwrap();
    let names: Vec<_> = recordings.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "fr-timer.wav",
            "fr-reminder.wav",
            "fr-lights.wav",
            "fr-two-requests.wav",
            "en-weather.wav",
        ]
    );
    assert_eq!(recordings[4].lang, Lang::En);
    for recording in &recordings {
        // 0.5 s of silence before the speech, 1 s after it.
        let length = recording.samples.len() as f64 / f64::from(SAMPLE_RATE);
        let last = recording.utterances.last().unwrap();
        assert!((recording.utterances[0].start - 0.5).abs() < 1e-9);
        assert!(
            (length - last.end - 1.0).abs() < 0.002,
            "{}",
            recording.name
        );
        // Speech, not silence, between the bounds.
        let peak = recording
            .samples
            .iter()
            .fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.1, "{}: peak {peak}", recording.name);
    }

    let references: Vec<&[Utterance]> =
        recordings.iter().map(|r| r.utterances.as_slice()).collect();
    let mut engine = ScriptedRecognizer::from_reference(&references, 0.1, 0.5);
    let replayer = Replayer::new(Duration::from_millis(20), Pace::Paced { speed: 1.0 }).unwrap();
    let results =
        jarvis_bench::run(&recordings, &mut engine, &replayer, &ManualClock::new()).unwrap();
    let summary = Summary::of(&results);
    assert_eq!(summary.wer.errors(), 0);
    assert_eq!(summary.final_delay.unwrap().count, 6);
}
