//! `jarvis-bench`: replays a corpus into a speech engine and writes a
//! report.
//!
//! ```text
//! jarvis-bench stt --corpus crates/jarvis-bench/corpus/ci --out reports --load-cpu 4
//! jarvis-bench tts --answers crates/jarvis-bench/corpus/tts/answers.jsonl --out reports \
//!     --engine pocket --model <dir> --voice en=<wav> --threads 2
//! ```
//!
//! Measure one thing at a time, with no compilation running: the report
//! gives the background load, but cannot tell a build from a bench.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context as _;
use clap::{Parser, Subcommand, ValueEnum};
use jarvis_bench::corpus;
use jarvis_bench::fake::ScriptedRecognizer;
use jarvis_bench::load::{BackgroundLoad, Load};
use jarvis_bench::machine::Machine;
use jarvis_bench::metrics::Summary;
use jarvis_bench::metrics::resources::ResourceMonitor;
use jarvis_bench::replay::{Pace, SystemClock};
use jarvis_bench::report::Report;
use jarvis_bench::{Recognizer, Replayer};

mod tts_command;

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
    /// Speech synthesis: time to the first sound, gaps between sentences,
    /// real-time factor, CPU and memory.
    Tts(tts_command::TtsArgs),
    /// Speech detection: start and end of speech, triggers on noise, time
    /// per frame.
    Vad(jarvis_bench::vad::VadArgs),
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
    let filter = tracing_subscriber::EnvFilter::builder()
        .with_default_directive(tracing::level_filters::LevelFilter::INFO.into())
        .from_env()?;
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    match Cli::parse().command {
        Command::Stt(args) => stt(&args),
        Command::Tts(args) => tts_command::tts(&args),
        Command::Vad(args) => jarvis_bench::vad::run(&args),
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
    // Everything that can fail without the measure fails before it.
    let corpus = corpus_name(&args.corpus)?;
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
    let mut recognizer: Box<dyn Recognizer> = match args.engine {
        Engine::Fake => Box::new(ScriptedRecognizer::from_reference(
            &recordings,
            args.fake_partial_delay,
            args.fake_final_delay,
        )),
    };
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

/// Name of the corpus folder, for the report and its file name.
fn corpus_name(dir: &std::path::Path) -> anyhow::Result<String> {
    let dir = dir.canonicalize()?;
    let name = dir.file_name().context("the corpus folder has no name")?;
    Ok(name.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jarvis_protocol::Lang;

    use crate::tts_command::{parse_voice, sherpa_settings};

    #[test]
    fn a_voice_names_its_language() {
        assert_eq!(
            parse_voice("fr=voices/estelle.wav"),
            Ok((Lang::Fr, "voices/estelle.wav".to_owned()))
        );
        assert_eq!(parse_voice("en=3"), Ok((Lang::En, "3".to_owned())));
        assert!(parse_voice("de=3").is_err());
        assert!(parse_voice("voices/estelle.wav").is_err());
    }

    #[test]
    fn supertonic_voices_are_speaker_ids() {
        let cli = Cli::try_parse_from([
            "jarvis-bench",
            "tts",
            "--answers",
            "a.jsonl",
            "--out",
            "out",
            "--engine",
            "supertonic",
            "--model",
            "models/supertonic",
            "--voice",
            "fr=x",
        ])
        .unwrap();
        let Command::Tts(args) = cli.command else {
            panic!("tts command");
        };
        assert!(sherpa_settings(&args).is_err(), "« x » is no speaker id");
    }

    /// A run that would measure nothing, or report a niceness Linux does
    /// not apply (it stops at 19), is refused.
    #[test]
    fn repeat_and_load_niceness_are_bounded() {
        let parse = |extra: &[&str]| {
            let mut args = vec![
                "jarvis-bench",
                "tts",
                "--answers",
                "a.jsonl",
                "--out",
                "out",
            ];
            args.extend_from_slice(extra);
            Cli::try_parse_from(args)
        };
        assert!(parse(&["--repeat", "0"]).is_err());
        assert!(parse(&["--repeat", "1"]).is_ok());
        assert!(parse(&["--load-cpu", "4", "--load-nice", "20"]).is_err());
        assert!(parse(&["--load-cpu", "4", "--load-nice", "19"]).is_ok());
        assert!(parse(&["--load-nice", "10"]).is_err(), "no load to nice");
    }
}
