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

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use clap::{Parser, Subcommand, ValueEnum};
use jarvis_bench::corpus;
use jarvis_bench::fake::ScriptedRecognizer;
use jarvis_bench::load::{BackgroundLoad, Load};
use jarvis_bench::machine::Machine;
use jarvis_bench::metrics::Summary;
use jarvis_bench::metrics::resources::ResourceMonitor;
use jarvis_bench::replay::EngineInfo;
use jarvis_bench::replay::{Pace, SystemClock};
use jarvis_bench::report::Report;
use jarvis_bench::tts::fake::FakeVoice;
use jarvis_bench::tts::report::{LangSummary, TtsReport};
use jarvis_bench::tts::sherpa::{Model, SherpaSettings, SherpaTts};
use jarvis_bench::tts::{answers, measure};
use jarvis_bench::{Recognizer, Replayer, wav};
use jarvis_protocol::Lang;
use jarvis_voice::{SpeakerSettings, Speech, TtsEngine};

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
    Tts(TtsArgs),
}

#[derive(Debug, clap::Args)]
struct TtsArgs {
    /// Answers to speak: one JSON object per line (`lang`, `sentences`).
    #[arg(long)]
    answers: PathBuf,
    /// Folder of the reports.
    #[arg(long)]
    out: PathBuf,
    /// Folder for the speech of each answer, as WAV files to listen to.
    #[arg(long)]
    wav_out: Option<PathBuf>,
    /// Voice under test.
    #[arg(long, value_enum, default_value_t = Voice::Fake)]
    engine: Voice,
    /// Model folder (a sherpa-onnx voice).
    #[arg(long, required_if_eq_any([("engine", "pocket"), ("engine", "supertonic"), ("engine", "vits")]))]
    model: Option<PathBuf>,
    /// Voice of a language: `en=<reference wav>` for Pocket TTS,
    /// `fr=<speaker id>` for Supertonic and VITS (one language for VITS).
    #[arg(long, value_parser = parse_voice)]
    voice: Vec<(Lang, String)>,
    /// Seconds of the reference recording used (Pocket TTS).
    #[arg(long, default_value_t = 10.0)]
    reference_seconds: f32,
    /// Inference threads.
    #[arg(long, default_value_t = 2)]
    threads: u32,
    /// Sampler steps (a sherpa-onnx voice).
    #[arg(long, default_value_t = 5)]
    steps: u32,
    /// The queue's `min_sentence_chars`.
    #[arg(long, default_value_t = 0)]
    min_sentence_chars: usize,
    /// Speaks each answer this many times.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u16).range(1..))]
    repeat: u16,
    /// Runs `stress-ng --cpu <N>` during the measure, then stops it.
    #[arg(long, value_name = "N")]
    load_cpu: Option<u32>,
    /// Niceness of that load: 10 has it yield to the bench, as Jarvis's
    /// voice threads would run above other programs (Unix only).
    #[arg(long, default_value_t = 0, requires = "load_cpu",
          value_parser = clap::value_parser!(u32).range(0..=19))]
    load_nice: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Voice {
    /// 50 ms + 2 ms per character, 60 ms of silence per character: checks
    /// the bench, not a model.
    Fake,
    /// Kyutai's Pocket TTS through sherpa-onnx.
    Pocket,
    /// Supertone's Supertonic 3 through sherpa-onnx.
    Supertonic,
    /// A VITS voice without espeak-ng (characters or a lexicon) through
    /// sherpa-onnx: one language.
    Vits,
}

/// Parses `fr=<voice>`.
fn parse_voice(text: &str) -> Result<(Lang, String), String> {
    let (lang, path) = text
        .split_once('=')
        .ok_or_else(|| format!("expected <lang>=<wav>, got {text}"))?;
    let lang = match lang {
        "fr" => Lang::Fr,
        "en" => Lang::En,
        other => return Err(format!("unknown language {other}")),
    };
    Ok((lang, path.to_owned()))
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
        Command::Tts(args) => tts(&args),
    }
}

fn tts(args: &TtsArgs) -> anyhow::Result<()> {
    let once = answers::load(&args.answers)
        .with_context(|| format!("answers {}", args.answers.display()))?;
    let answers: Vec<_> = (0..args.repeat)
        .flat_map(|_| once.iter().cloned())
        .collect();
    std::fs::create_dir_all(&args.out)
        .with_context(|| format!("reports folder {}", args.out.display()))?;
    if let Some(dir) = &args.wav_out {
        std::fs::create_dir_all(dir).with_context(|| format!("WAV folder {}", dir.display()))?;
    }
    let sherpa = sherpa_settings(args)?;

    let background = args
        .load_cpu
        .map(|workers| BackgroundLoad::stress_ng_niced(workers, args.load_nice))
        .transpose()?;
    let load = background.as_ref().map_or(Load::Idle, |b| b.load().clone());
    let machine = Machine::current();
    let date = jiff::Timestamp::now()
        .round(jiff::Unit::Second)?
        .to_string();
    tracing::info!(answers = answers.len(), ?load, "measuring");

    // Started before the engine, so its model's memory is counted.
    let monitor = ResourceMonitor::start(Duration::from_millis(500))?;
    let loading = Instant::now();
    let engine = load_voice(args, sherpa.as_ref());
    let load_seconds = loading.elapsed().as_secs_f64();
    let settings = SpeakerSettings {
        min_sentence_chars: args.min_sentence_chars,
    };
    let mut langs: Vec<Lang> = answers.iter().map(|a| a.lang).collect();
    langs.sort_unstable();
    langs.dedup();
    let mut warm_up_seconds = 0.0;
    let spoken = engine.and_then(|(mut engine, info)| {
        warm_up_seconds = measure::warm_up(engine.as_mut(), &langs)?.as_secs_f64();
        measure::speak_all(engine, &answers, &settings, Duration::from_secs(120))
            .map(|spoken| (spoken, info))
            .map_err(Into::into)
    });
    let resources = monitor.stop();
    let stopped = background.map(BackgroundLoad::stop).transpose();
    let (spoken, engine) = match spoken {
        Ok(spoken) => spoken,
        Err(error) => {
            if let Err(other) = &resources {
                tracing::warn!(error = %other, "resource monitor");
            }
            if let Err(other) = &stopped {
                tracing::warn!(error = %other, "background load");
            }
            return Err(error);
        }
    };
    let resources = resources?;
    stopped?;

    // The first round only: the others say the same.
    let (results, mut speeches): (Vec<_>, Vec<_>) =
        spoken.into_iter().map(|s| (s.result, s.speech)).unzip();
    speeches.truncate(once.len());
    let report = TtsReport {
        date,
        voices: args
            .voice
            .iter()
            .map(|(lang, voice)| {
                let name = Path::new(voice)
                    .file_name()
                    .map_or_else(|| voice.clone(), |n| n.to_string_lossy().into_owned());
                (*lang, name)
            })
            .collect(),
        engine,
        machine,
        load,
        min_sentence_chars: args.min_sentence_chars,
        resources,
        load_seconds,
        warm_up_seconds,
        langs: [Lang::Fr, Lang::En]
            .into_iter()
            .filter_map(|lang| LangSummary::of(lang, &results))
            .collect(),
        answers: results,
    };
    if let Some(dir) = &args.wav_out {
        write_wavs(dir, &report, &speeches)?;
    }
    let (json, markdown) = report.write(&args.out)?;
    tracing::info!(json = %json.display(), markdown = %markdown.display(), "report written");
    Ok(())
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

/// Loads the voice the arguments ask for.
fn load_voice(
    args: &TtsArgs,
    sherpa: Option<&SherpaSettings>,
) -> anyhow::Result<(Box<dyn TtsEngine>, EngineInfo)> {
    match (args.engine, sherpa) {
        (Voice::Fake, _) => Ok((
            Box::new(FakeVoice::new(
                Duration::from_millis(50),
                Duration::from_millis(2),
                Duration::from_millis(60),
            )),
            EngineInfo {
                name: "fake".to_owned(),
                model: "fake".to_owned(),
                version: env!("CARGO_PKG_VERSION").to_owned(),
                threads: args.threads,
            },
        )),
        (_, Some(settings)) => SherpaTts::load(settings)
            .map(|tts| {
                (
                    Box::new(tts) as Box<dyn TtsEngine>,
                    SherpaTts::info(settings),
                )
            })
            .map_err(Into::into),
        (_, None) => Err(anyhow::anyhow!("--model is required")),
    }
}

/// Writes the speech of each answer to `dir`, to listen to, named after
/// the report so that no run overwrites another's.
fn write_wavs(dir: &Path, report: &TtsReport, speeches: &[Speech]) -> anyhow::Result<()> {
    let stem = report.stem();
    for (index, (answer, speech)) in report.answers.iter().zip(speeches).enumerate() {
        let lang = format!("{:?}", answer.lang).to_lowercase();
        let path = dir.join(format!("{stem}-{index:02}-{lang}.wav"));
        wav::write_at(&path, &speech.samples, speech.sample_rate)?;
    }
    Ok(())
}

/// The sherpa-onnx voice the arguments ask for, if any.
fn sherpa_settings(args: &TtsArgs) -> anyhow::Result<Option<SherpaSettings>> {
    let model = match args.engine {
        Voice::Fake => return Ok(None),
        Voice::Pocket => Model::Pocket {
            voices: args
                .voice
                .iter()
                .map(|(lang, wav)| (*lang, PathBuf::from(wav)))
                .collect(),
            reference_seconds: args.reference_seconds,
        },
        Voice::Supertonic => Model::Supertonic {
            voices: args
                .voice
                .iter()
                .map(|(lang, sid)| {
                    sid.parse()
                        .map(|sid| (*lang, sid))
                        .with_context(|| format!("speaker id {sid}"))
                })
                .collect::<anyhow::Result<_>>()?,
        },
        Voice::Vits => {
            let [(lang, sid)] = args.voice.as_slice() else {
                anyhow::bail!("a VITS voice speaks one language: give one --voice");
            };
            Model::Vits {
                voice: (
                    *lang,
                    sid.parse().with_context(|| format!("speaker id {sid}"))?,
                ),
            }
        }
    };
    let model_dir = args.model.clone().context("--model is required")?;
    Ok(Some(SherpaSettings {
        model_dir,
        model,
        threads: args.threads,
        steps: args.steps,
    }))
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
