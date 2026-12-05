//! A fake engine through the whole bench: corpus on disk, replay, metrics,
//! resources and report, with numbers known in advance (JAR-83).

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use jarvis_bench::corpus::{self, REFERENCE_FILE, Utterance};
use jarvis_bench::fake::ScriptedRecognizer;
use jarvis_bench::load::Load;
use jarvis_bench::machine::Machine;
use jarvis_bench::metrics::Summary;
use jarvis_bench::metrics::resources::ResourceMonitor;
use jarvis_bench::replay::{EngineError, EngineInfo, Hypothesis, ManualClock, Pace, SystemClock};
use jarvis_bench::report::Report;
use jarvis_bench::wav::{self, SAMPLE_RATE};
use jarvis_bench::{Recognizer, Replayer};

/// Two recordings of silence: what counts is the reference and the script.
#[allow(clippy::unwrap_used, reason = "test helper")]
fn write_corpus(dir: &Path) {
    std::fs::write(
        dir.join(REFERENCE_FILE),
        concat!(
            r#"{"audio":"timer.wav","start":0.4,"end":2.0,"lang":"fr","text":"Mets un minuteur de 3 minutes."}"#,
            "\n",
            r#"{"audio":"lights.wav","start":0.2,"end":1.0,"lang":"en","text":"Turn the lights off."}"#,
            "\n",
            r#"{"audio":"lights.wav","start":1.6,"end":2.4,"lang":"en","text":"Thank you, Jarvis."}"#,
            "\n",
        ),
    )
    .unwrap();
    let seconds = |s: usize| vec![0.0; s * SAMPLE_RATE as usize];
    wav::write(&dir.join("timer.wav"), &seconds(3)).unwrap();
    wav::write(&dir.join("lights.wav"), &seconds(3)).unwrap();
}

fn references(recordings: &[corpus::Recording]) -> Vec<&[Utterance]> {
    recordings.iter().map(|r| r.utterances.as_slice()).collect()
}

/// The ticket's known cases: a sentence with one error, a known delay.
#[test]
fn known_errors_and_delays_come_out_exact() {
    let dir = tempfile::tempdir().unwrap();
    write_corpus(dir.path());
    let recordings = corpus::load(dir.path()).unwrap();
    assert_eq!(recordings.len(), 2);

    // Word for word, but « minutes » heard as « minute »: one substitution
    // in 6 + 4 + 3 = 13 words. Partials 0.1 s and finals 0.4 s after the
    // speech; the engine costs a quarter of real time.
    let clock = Arc::new(ManualClock::new());
    let mut scripts = ScriptedRecognizer::from_reference(&references(&recordings), 0.1, 0.4)
        .with_cost(Arc::clone(&clock), 0.25);
    let replayer = Replayer::new(Duration::from_millis(20), Pace::Paced { speed: 1.0 }).unwrap();
    let mut engine = Misheard {
        inner: &mut scripts,
        from: "minutes.",
        to: "minute.",
    };
    let results = jarvis_bench::run(&recordings, &mut engine, &replayer, clock.as_ref()).unwrap();
    let summary = Summary::of(&results);

    assert_eq!(summary.wer.reference_words, 13);
    assert_eq!(summary.wer.substitutions, 1);
    assert_eq!(summary.wer.errors(), 1);
    assert!((summary.wer_rate - 1.0 / 13.0).abs() < 1e-12);
    assert_eq!(results[0].transcript, "Mets un minuteur de 3 minute.");

    // Every utterance's final text 0.4 s after its end of speech, plus the
    // 5 ms the engine takes on the frame that ends there: frames of 20 ms
    // end on the delays exactly, the manual clock adds no jitter.
    let final_delay = summary.final_delay.unwrap();
    assert_eq!(final_delay.count, 3);
    assert!((final_delay.median - 0.405).abs() < 1e-6, "{final_delay:?}");
    assert!((final_delay.max - 0.405).abs() < 1e-6, "{final_delay:?}");

    // Each word's first partial 0.1 s after its end, plus up to a frame
    // (word ends fall anywhere in a frame) and the 5 ms of computation.
    let partial = summary.partial_delay.unwrap();
    assert_eq!(partial.count, 12, "the misheard word is never matched");
    assert!(partial.mean >= 0.105 - 1e-6, "{partial:?}");
    assert!(partial.max <= 0.125 + 1e-6, "{partial:?}");

    // A quarter of real time inside the engine.
    assert!(
        (summary.real_time_factor - 0.25).abs() < 1e-6,
        "{summary:?}"
    );
    assert!((summary.audio_seconds - 6.0).abs() < 1e-9);
}

/// Hears one word wrong, everything else as its inner engine.
struct Misheard<'a> {
    inner: &'a mut ScriptedRecognizer,
    from: &'static str,
    to: &'static str,
}

impl Misheard<'_> {
    fn fix(&self, mut hypotheses: Vec<Hypothesis>) -> Vec<Hypothesis> {
        for hypothesis in &mut hypotheses {
            hypothesis.text = hypothesis.text.replace(self.from, self.to);
        }
        hypotheses
    }
}

impl Recognizer for Misheard<'_> {
    fn describe(&self) -> EngineInfo {
        self.inner.describe()
    }

    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Hypothesis>, EngineError> {
        let out = self.inner.accept(samples)?;
        Ok(self.fix(out))
    }

    fn finish(&mut self) -> Result<Vec<Hypothesis>, EngineError> {
        let out = self.inner.finish()?;
        Ok(self.fix(out))
    }
}

/// The real clock at 10×, with resources, then the report on disk.
#[test]
fn a_real_time_replay_writes_a_complete_report() {
    let dir = tempfile::tempdir().unwrap();
    write_corpus(dir.path());
    let recordings = corpus::load(dir.path()).unwrap();
    let mut engine = ScriptedRecognizer::from_reference(&references(&recordings), 0.2, 0.6);
    let replayer = Replayer::new(Duration::from_millis(20), Pace::Paced { speed: 10.0 }).unwrap();

    let monitor = ResourceMonitor::start(Duration::from_millis(200)).unwrap();
    let started = std::time::Instant::now();
    let results =
        jarvis_bench::run(&recordings, &mut engine, &replayer, &SystemClock::start()).unwrap();
    let elapsed = started.elapsed();
    let resources = monitor.stop().unwrap();

    // 6 s of audio at 10×: about 0.6 s, never less.
    assert!(elapsed >= Duration::from_millis(590), "{elapsed:?}");
    let summary = Summary::of(&results);
    assert_eq!(summary.wer.errors(), 0);
    // On the real clock, a delay is the scripted one plus at most a frame
    // and the scheduler's lateness, times the speed.
    let final_delay = summary.final_delay.unwrap();
    assert!(final_delay.median >= 0.6 - 1e-6, "{final_delay:?}");
    assert!(final_delay.median < 1.2, "{final_delay:?}");

    let report = Report {
        date: "2026-12-05T18:00:00Z".into(),
        corpus: "ci".into(),
        engine: engine.describe(),
        machine: Machine::current(),
        load: Load::Idle,
        pace: Pace::Paced { speed: 10.0 },
        frame_ms: 20,
        resources,
        summary,
        recordings: results,
    };
    let out = tempfile::tempdir().unwrap();
    let (json, markdown) = report.write(out.path()).unwrap();
    assert_eq!(
        json.file_name().unwrap(),
        "ci-fake-idle-20261205T180000Z.json"
    );
    // Floats may lose their last bit in JSON: compare what is exact.
    let read: Report = serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    assert_eq!(read.engine, report.engine);
    assert_eq!(read.summary.wer, report.summary.wer);
    assert_eq!(read.recordings.len(), 2);
    assert_eq!(
        read.recordings[1].transcript,
        report.recordings[1].transcript
    );

    let markdown = std::fs::read_to_string(markdown).unwrap();
    assert!(
        markdown.starts_with("# Speech recognition bench: fake\n"),
        "{markdown}"
    );
    assert!(markdown.contains("- Background load: none started by the bench;"));
    assert!(
        markdown.contains("| 0.0 % (0 errors / 13 words) |"),
        "{markdown}"
    );
    assert!(
        markdown.contains("| timer.wav | 3.0 s | 0.0 % |"),
        "{markdown}"
    );
    assert!(markdown.contains("Mets un minuteur de 3 minutes."));
}
