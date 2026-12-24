//! The `stt` command: replays a corpus into a speech recognizer and writes
//! a report.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context as _;
use clap::ValueEnum;
use jarvis_bench::corpus;
use jarvis_bench::engines::Streaming;
use jarvis_bench::fake::ScriptedRecognizer;
use jarvis_bench::load::{BackgroundLoad, Load};
use jarvis_bench::machine::Machine;
use jarvis_bench::metrics::Summary;
use jarvis_bench::metrics::normalize::Lang;
use jarvis_bench::metrics::resources::ResourceMonitor;
use jarvis_bench::replay::{Pacing, SystemClock};
use jarvis_bench::report::Report;
use jarvis_bench::{Recognizer, Replayer};
use jarvis_voice::TransducerSettings;

#[derive(Debug, clap::Args)]
pub(crate) struct SttArgs {
    /// Corpus folder: `reference.jsonl` and the WAV files it names.
    #[arg(long)]
    corpus: PathBuf,
    /// Folder of the reports.
    #[arg(long)]
    out: PathBuf,
    /// Engine under test.
    #[arg(long, value_enum, default_value_t = Engine::Fake)]
    engine: Engine,
    /// Replay speed: 1 is real time, 4 four times faster.
    #[arg(long, default_value_t = 1.0)]
    speed: f64,
    /// Gives every frame as soon as the engine takes it: real-time factor
    /// only, no delays.
    #[arg(long, conflicts_with = "speed")]
    unpaced: bool,
    /// Length of a frame given to the engine, in milliseconds.
    #[arg(long, default_value_t = 20)]
    frame_ms: u64,
    /// Runs `stress-ng --cpu <N>` during the measure, then stops it.
    #[arg(long, value_name = "N")]
    load_cpu: Option<u32>,
    /// Model folder of a real engine, as sherpa-onnx packages it.
    #[arg(long, required_if_eq("engine", "transducer"))]
    model: Option<PathBuf>,
    /// Inference threads of a real engine.
    #[arg(long, default_value_t = 2)]
    threads: u16,
    /// Silence that ends an utterance, in milliseconds: the transducer's
    /// endpoint rule.
    #[arg(long, default_value_t = 800)]
    end_silence_ms: u64,
    /// Longest utterance, in seconds: longer speech is cut.
    #[arg(long, default_value_t = 20)]
    max_utterance_s: u64,
    /// Transducer: silence that ends an utterance without text (rule 1), in
    /// milliseconds.
    #[arg(long, default_value_t = 2_400)]
    silence_without_text_ms: u64,
    /// Transducer: audio given again after an end of utterance with text,
    /// in milliseconds.
    #[arg(long, default_value_t = 1_000)]
    replay_after_text_ms: u64,
    /// Transducer: audio given again after an end of utterance without
    /// text, in milliseconds.
    #[arg(long, default_value_t = 1_000)]
    replay_without_text_ms: u64,
    /// Transducer: decode greedily, without « Jarvis » as hotwords of a
    /// beam search, to compare with the name boosted.
    #[arg(long)]
    no_name_boost: bool,
    /// Language of the speech: a transducer that takes one (Nemotron)
    /// detects it when it is not given.
    #[arg(long, value_enum)]
    lang: Option<Lang>,
    /// Fake engine: delay of a word in a partial after its end, in seconds.
    #[arg(long, default_value_t = 0.2)]
    fake_partial_delay: f64,
    /// Fake engine: delay of the final text after the end of speech, in
    /// seconds.
    #[arg(long, default_value_t = 0.6)]
    fake_final_delay: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Engine {
    /// Says the reference at fixed delays: checks the bench, not a model.
    Fake,
    /// A streaming transducer (Nemotron, Zipformer), as the product runs it.
    Transducer,
}

pub(crate) fn stt(args: &SttArgs) -> anyhow::Result<()> {
    let recordings =
        corpus::load(&args.corpus).with_context(|| format!("corpus {}", args.corpus.display()))?;
    let pace = Pacing::from_unpaced(args.unpaced).pace(args.speed);
    let replayer = Replayer::new(Duration::from_millis(args.frame_ms), pace)?;
    // Everything that can fail without the measure fails before it.
    let corpus = jarvis_bench::corpus::name(&args.corpus)
        .with_context(|| format!("corpus {}", args.corpus.display()))?;
    std::fs::create_dir_all(&args.out)
        .with_context(|| format!("reports folder {}", args.out.display()))?;

    let background = args.load_cpu.map(BackgroundLoad::stress_ng).transpose()?;
    let load = background.as_ref().map_or(Load::Idle, |b| b.load().clone());
    let machine = Machine::current();
    let date = jiff::Timestamp::now()
        .round(jiff::Unit::Second)?
        .to_string();
    tracing::info!(recordings = recordings.len(), ?load, "measuring");

    // Started before the engine, so its model's memory is counted.
    let monitor = ResourceMonitor::start(Duration::from_millis(500))?;
    // On an error the load's drop stops it.
    let mut recognizer = open_engine(args, &recordings)?;
    let replays = jarvis_bench::replay_all(
        &recordings,
        recognizer.as_mut(),
        &replayer,
        &SystemClock::start(),
    );
    let resources = monitor.stop();
    let stopped = background.map(BackgroundLoad::stop).transpose();
    // The engine's error first, as it says why the measure failed; the
    // others are logged.
    let replays = match replays {
        Ok(replays) => replays,
        Err(error) => {
            if let Err(other) = &resources {
                tracing::warn!(error = %other, "resource monitor");
            }
            if let Err(other) = &stopped {
                tracing::warn!(error = %other, "background load");
            }
            return Err(error.into());
        }
    };
    let resources = resources?;
    stopped?;

    let results = jarvis_bench::score(&recordings, &replays);
    let report = Report {
        date,
        corpus,
        engine: recognizer.describe(),
        machine,
        load,
        pace,
        frame_ms: args.frame_ms,
        resources,
        summary: Summary::of(&results),
        recordings: results,
    };
    let (json, markdown) = report.write(&args.out)?;
    tracing::info!(json = %json.display(), markdown = %markdown.display(), "report written");
    Ok(())
}

/// Loads the engine under test.
fn open_engine(
    args: &SttArgs,
    recordings: &[corpus::Recording],
) -> anyhow::Result<Box<dyn Recognizer>> {
    Ok(match args.engine {
        Engine::Fake => Box::new(ScriptedRecognizer::from_reference(
            recordings,
            args.fake_partial_delay,
            args.fake_final_delay,
        )),
        Engine::Transducer => Box::new(Streaming::open(
            args.model.as_deref().context("--model is required")?,
            &TransducerSettings {
                threads: args.threads,
                end_silence: Duration::from_millis(args.end_silence_ms),
                max_utterance: Duration::from_secs(args.max_utterance_s),
                silence_without_text: Duration::from_millis(args.silence_without_text_ms),
                lang: args.lang.map(Into::into),
                replay_after_text: Duration::from_millis(args.replay_after_text_ms),
                replay_without_text: Duration::from_millis(args.replay_without_text_ms),
                name_boost: !args.no_name_boost,
            },
        )?),
    })
}
