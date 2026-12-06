//! `jarvis-bench`: replays a corpus into a speech engine and writes a
//! report.
//!
//! ```text
//! jarvis-bench stt --corpus crates/jarvis-bench/corpus/ci --out reports --load-cpu 4
//! jarvis-bench tts --answers crates/jarvis-bench/corpus/tts/answers.jsonl --out reports \
//!     --engine pocket --model <dir> --voice en=<wav> --threads 2
//! jarvis-bench stt --corpus <dir> --out reports --engine transducer \
//!     --model <models>/nemotron-3.5-asr-streaming-560ms-int8 --threads 2
//! jarvis-bench stt --corpus <dir> --out reports --engine canary --lang fr \
//!     --model <models>/canary-180m-flash-int8 --vad-model <models>/silero-vad-v5/silero_vad.onnx
//! jarvis-bench chain idle --recording <wav> --vad-model <models>/silero-vad-v6/silero_vad.onnx \
//!     --kws-model <models>/kws-zipformer-gigaspeech-3.3m --out reports
//! jarvis-bench chain stop --answers crates/jarvis-bench/corpus/tts/answers.jsonl \
//!     --voice-model <models>/vits-coqui-fr-css10 --out reports
//! ```
//!
//! Measure one thing at a time, with no compilation running: the report
//! gives the background load, but cannot tell a build from a bench.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context as _;
use clap::{Parser, Subcommand, ValueEnum};
use jarvis_bench::corpus;
use jarvis_bench::engines::offline::{OfflineKind, OfflineModel};
use jarvis_bench::engines::window::{DetectorGate, SlidingWindow};
use jarvis_bench::engines::{Streaming, model_name, sherpa_onnx_version};
use jarvis_bench::fake::ScriptedRecognizer;
use jarvis_bench::load::{BackgroundLoad, Load};
use jarvis_bench::machine::Machine;
use jarvis_bench::metrics::Summary;
use jarvis_bench::metrics::normalize::Lang;
use jarvis_bench::metrics::resources::ResourceMonitor;
use jarvis_bench::replay::{EngineInfo, Pace, SystemClock};
use jarvis_bench::report::Report;
use jarvis_bench::wav::SAMPLE_RATE;
use jarvis_bench::{Recognizer, Replayer};
use jarvis_voice::{
    SileroVad, SileroVadSettings, SpeechDetector, SpeechDetectorSettings, TransducerSettings,
};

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
    /// The voice chain prototype: CPU of the listening chain at rest, and
    /// the delay from `tts.stop()` to silence.
    Chain(jarvis_bench::chain::ChainArgs),
    /// Echo cancellation: Jarvis's voice through a simulated room under a
    /// person's voice, cleaned by the canceller; echo removed, voice kept,
    /// and corpora for `stt` to measure the word error rate.
    Echo(jarvis_bench::echo::run::EchoArgs),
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
    /// Model folder of a real engine, as sherpa-onnx packages it.
    #[arg(long, required_if_eq_any = [("engine", "transducer"), ("engine", "parakeet"), ("engine", "canary")])]
    model: Option<PathBuf>,
    /// Inference threads of a real engine.
    #[arg(long, default_value_t = 2)]
    threads: u16,
    /// Silence that ends an utterance, in milliseconds: the transducer's
    /// endpoint rule, or the speech detector's for a sliding window.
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
    /// Language of the speech: Canary needs it; a transducer that takes
    /// one (Nemotron) detects it when it is not given.
    #[arg(long, value_enum, required_if_eq("engine", "canary"))]
    lang: Option<Lang>,
    /// Silero VAD model of a sliding window.
    #[arg(long, required_if_eq_any = [("engine", "parakeet"), ("engine", "canary")])]
    vad_model: Option<PathBuf>,
    /// Sliding window: audio between two transcriptions of the utterance, in
    /// milliseconds.
    #[arg(long, default_value_t = 1_000)]
    window_step_ms: u64,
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
    /// Parakeet TDT in a sliding window.
    Parakeet,
    /// Canary in a sliding window, told the language.
    Canary,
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
        Command::Chain(args) => jarvis_bench::chain::run(&args),
        Command::Echo(args) => jarvis_bench::echo::run::run(&args),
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
    let model = || args.model.as_deref().context("--model is required");
    let end_silence = Duration::from_millis(args.end_silence_ms);
    let max_utterance = Duration::from_secs(args.max_utterance_s);
    let window = |kind: OfflineKind| -> anyhow::Result<Box<dyn Recognizer>> {
        let dir = model()?;
        let vad_model = args
            .vad_model
            .as_deref()
            .context("--vad-model is required")?;
        let offline = OfflineModel::open(dir, kind, args.threads)?;
        let silero = SileroVad::open(
            vad_model,
            &SileroVadSettings {
                threshold: 0.5,
                min_silence: end_silence,
                min_speech: Duration::from_millis(250),
                max_speech: max_utterance,
                threads: 1,
            },
        )?;
        // The history holds the longest utterance, from the audio kept
        // before it to the silence that ends it, with a margin.
        let pre_speech = Duration::from_millis(300);
        let detector = SpeechDetector::new(
            silero,
            &SpeechDetectorSettings {
                history: pre_speech + max_utterance + end_silence + Duration::from_secs(1),
                pre_speech,
            },
        )?;
        let vad = DetectorGate::new(detector);
        let step = usize::try_from(args.window_step_ms * u64::from(SAMPLE_RATE) / 1_000)?;
        let lang = match kind {
            OfflineKind::Parakeet => "auto".to_owned(),
            OfflineKind::Canary { lang } => lang.code().to_owned(),
        };
        let info = EngineInfo {
            name: "sherpa-onnx-window".into(),
            model: format!(
                "{}, step {} ms, end silence {} ms (Silero VAD), language {lang}",
                model_name(dir),
                args.window_step_ms,
                args.end_silence_ms
            ),
            version: sherpa_onnx_version(),
            threads: u32::from(args.threads),
        };
        Ok(Box::new(SlidingWindow::new(offline, vad, step, info)?))
    };
    Ok(match args.engine {
        Engine::Fake => Box::new(ScriptedRecognizer::from_reference(
            recordings,
            args.fake_partial_delay,
            args.fake_final_delay,
        )),
        Engine::Transducer => Box::new(Streaming::open(
            model()?,
            &TransducerSettings {
                threads: args.threads,
                end_silence,
                max_utterance,
                silence_without_text: Duration::from_millis(args.silence_without_text_ms),
                lang: args.lang.map(Into::into),
                replay_after_text: Duration::from_millis(args.replay_after_text_ms),
                replay_without_text: Duration::from_millis(args.replay_without_text_ms),
            },
        )?),
        Engine::Parakeet => window(OfflineKind::Parakeet)?,
        Engine::Canary => window(OfflineKind::Canary {
            lang: args.lang.context("--lang is required")?,
        })?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jarvis_protocol::Lang;

    use crate::tts_command::{kyutai_settings, parse_voice, sherpa_settings};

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

    #[test]
    fn a_kokoro_voice_speaks_english_and_only_it_takes_lexicons() {
        let parse = |extra: &[&str]| {
            let mut args = vec![
                "jarvis-bench",
                "tts",
                "--answers",
                "a.jsonl",
                "--out",
                "out",
                "--model",
                "models/kokoro",
            ];
            args.extend_from_slice(extra);
            let Command::Tts(args) = Cli::try_parse_from(args).unwrap().command else {
                panic!("tts command");
            };
            sherpa_settings(&args)
        };
        let english = parse(&[
            "--engine",
            "kokoro",
            "--voice",
            "en=3",
            "--lexicon",
            "x.txt",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(
            english.model,
            jarvis_bench::tts::sherpa::Model::Kokoro {
                speaker: 3,
                extra_lexicons: vec![std::path::PathBuf::from("x.txt")],
            }
        );
        assert!(parse(&["--engine", "kokoro", "--voice", "fr=3"]).is_err());
        assert!(parse(&["--engine", "kokoro", "--voice", "en=x"]).is_err());
        assert!(
            parse(&["--engine", "vits", "--voice", "en=0", "--lexicon", "x.txt"]).is_err(),
            "a lexicon for another voice would be ignored"
        );
        assert!(
            parse(&["--lexicon", "x.txt"]).is_err(),
            "nor the fake voice"
        );
    }

    #[test]
    fn kyutai_pocket_takes_voice_folders_and_only_it_a_precision() {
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
            let Command::Tts(args) = Cli::try_parse_from(args).unwrap().command else {
                panic!("tts command");
            };
            args
        };
        let args = parse(&[
            "--engine",
            "kyutai-pocket",
            "--voice",
            "fr=models/pocket-tts-fr-estelle",
            "--precision",
            "f32",
        ]);
        let settings = kyutai_settings(&args).unwrap().unwrap();
        assert_eq!(
            settings.voices,
            [(Lang::Fr, "models/pocket-tts-fr-estelle".into())]
        );
        assert_eq!(
            settings.precision,
            jarvis_bench::tts::kyutai::Precision::F32
        );
        assert!(sherpa_settings(&args).unwrap().is_none());
        assert!(kyutai_settings(&parse(&["--engine", "kyutai-pocket"])).is_err());
        assert!(sherpa_settings(&parse(&["--precision", "int8"])).is_err());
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
