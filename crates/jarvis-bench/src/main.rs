//! `jarvis-bench`: replays a corpus into a speech engine and writes a
//! report.
//!
//! ```text
//! jarvis-bench stt --corpus crates/jarvis-bench/corpus --out reports --load-cpu 4
//! ```
//!
//! Measure one thing at a time, with no compilation running: the report
//! gives the background load, but cannot tell a build from a bench.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context as _;
use clap::{Parser, Subcommand, ValueEnum};
use jarvis_bench::corpus::{self, Utterance};
use jarvis_bench::fake::ScriptedRecognizer;
use jarvis_bench::load::{BackgroundLoad, Load};
use jarvis_bench::machine::Machine;
use jarvis_bench::metrics::Summary;
use jarvis_bench::metrics::resources::ResourceMonitor;
use jarvis_bench::replay::{Pace, SystemClock};
use jarvis_bench::report::Report;
use jarvis_bench::{Recognizer, Replayer};

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Jarvis voice benches: replay audio files and measure an engine"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Speech recognition: word error rate, delays, real-time factor, CPU
    /// and memory.
    Stt(SttArgs),
}

#[derive(Debug, clap::Args)]
struct SttArgs {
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
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    match Cli::parse().command {
        Command::Stt(args) => stt(&args),
    }
}

fn stt(args: &SttArgs) -> anyhow::Result<()> {
    let recordings =
        corpus::load(&args.corpus).with_context(|| format!("corpus {}", args.corpus.display()))?;
    let pace = if args.unpaced {
        Pace::Unpaced
    } else {
        Pace::Paced { speed: args.speed }
    };
    let replayer = Replayer::new(Duration::from_millis(args.frame_ms), pace)?;
    let mut recognizer: Box<dyn Recognizer> = match args.engine {
        Engine::Fake => {
            let references: Vec<&[Utterance]> =
                recordings.iter().map(|r| r.utterances.as_slice()).collect();
            Box::new(ScriptedRecognizer::from_reference(
                &references,
                args.fake_partial_delay,
                args.fake_final_delay,
            ))
        }
    };

    let background = args.load_cpu.map(BackgroundLoad::stress_ng).transpose()?;
    let load = background.as_ref().map_or(Load::Idle, |b| b.load().clone());
    let machine = Machine::current();
    let date = jiff::Timestamp::now()
        .round(jiff::Unit::Second)?
        .to_string();
    tracing::info!(recordings = recordings.len(), ?load, "measuring");

    let monitor = ResourceMonitor::start(Duration::from_millis(500))?;
    let results = jarvis_bench::run(
        &recordings,
        recognizer.as_mut(),
        &replayer,
        &SystemClock::start(),
    );
    let resources = monitor.stop()?;
    if let Some(background) = background {
        background.stop()?;
    }
    let results = results?;

    let report = Report {
        date,
        corpus: corpus_name(&args.corpus)?,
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

/// Name of the corpus folder, for the report and its file name.
fn corpus_name(dir: &std::path::Path) -> anyhow::Result<String> {
    let dir = dir.canonicalize()?;
    let name = dir.file_name().context("the corpus folder has no name")?;
    Ok(name.to_string_lossy().into_owned())
}
