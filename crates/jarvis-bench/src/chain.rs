//! The voice chain prototype (JAR-87, questions 4 and 5 of JAR-42): the
//! listening chain at rest and the voice stop, on a machine without a
//! sound device.
//!
//! - [`microphone`]: a recording played in a loop at a sound card's pace,
//!   behind [`jarvis_voice::AudioBackend`].
//! - [`keyword`]: sherpa-onnx's keyword spotter, the prototype's first wake
//!   word.
//! - [`openwakeword`]: Jarvis's wake word, openWakeWord (JAR-94).
//! - [`takes`]: the wake word on the human's held-out takes, with or
//!   without the personal verifier (JAR-130).
//! - [`listen`]: capture, speech detection and wake word at rest, each
//!   stage timed (ENF-02: CPU < 3 %).
//! - [`device`]: a loudspeaker rendered at a sound card's pace, which notes
//!   the end of the sound.
//! - [`stop`]: answers spoken through the sentence queue and stopped while
//!   they sound (§6.1: silence < 100 ms).
//! - [`report`]: JSON and Markdown.

pub mod device;
pub mod keyword;
pub mod listen;
pub mod microphone;
pub mod openwakeword;
pub mod report;
pub mod stop;
pub mod takes;

use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context as _;
use jarvis_protocol::Lang;
use jarvis_voice::{
    AudioCapture, CaptureSettings, SileroVad, SileroVadSettings, SpeakerSettings, SpeechDetector,
    SpeechDetectorSettings, StreamFormat, TtsEngine,
};

use crate::load::{BackgroundLoad, Load};
use crate::machine::Machine;
use crate::metrics::resources::{ResourceMonitor, ResourceStats};
use crate::replay::EngineInfo;
use crate::tts::fake::{FAKE_SAMPLE_RATE, FakeVoice};
use crate::tts::sherpa::{Model, SherpaSettings, SherpaTts};
use keyword::{Spotter, SpotterSettings};
use listen::WakeGate;
use microphone::PacedMicrophone;
use openwakeword::Oww;
use report::{IdleReport, SourceInfo, StopReport};
use stop::StopPlan;

/// Silero VAD v6.3's settings, from ADR-0033.
const VAD_SETTINGS: SileroVadSettings = SileroVadSettings {
    threshold: 0.5,
    min_silence: Duration::from_millis(500),
    min_speech: Duration::from_millis(250),
    max_speech: Duration::from_secs(20),
    threads: 1,
};

/// Audio kept before a detected start (`pre_speech`, ADR-0033).
const PRE_SPEECH: Duration = Duration::from_millis(1_200);

/// Arguments of `jarvis-bench chain`.
#[derive(Debug, clap::Args)]
pub struct ChainArgs {
    #[command(subcommand)]
    command: ChainCommand,
}

#[derive(Debug, clap::Subcommand)]
enum ChainCommand {
    /// The listening chain at rest: capture, speech detection and wake
    /// word, and the CPU they use (ENF-02).
    Idle(IdleArgs),
    /// The voice stop: the delay from `tts.stop()` to silence (§6.1).
    Stop(StopArgs),
    /// The wake word on the held-out takes of `scripts/wakeword`'s
    /// `personal`: recall, close words and room false wakes per threshold.
    Takes(TakesArgs),
}

/// Arguments of `jarvis-bench chain takes`.
#[derive(Debug, clap::Args)]
struct TakesArgs {
    /// `takes.jsonl` of `personal`; its `eval_file` paths are read from its
    /// folder.
    #[arg(long)]
    takes: PathBuf,
    /// A models folder holding `jarvis-wakeword-features/` and
    /// `jarvis-wakeword/`.
    #[arg(long)]
    wake_models: PathBuf,
    /// A folder holding the user's `jarvis-verifier.onnx`.
    #[arg(long)]
    wake_verifier: Option<PathBuf>,
    /// Folder of the reports.
    #[arg(long)]
    out: PathBuf,
}

/// The background load of a measure.
#[derive(Debug, clap::Args)]
struct LoadArgs {
    /// Runs `stress-ng --cpu <N>` during the measure, then stops it.
    #[arg(long, value_name = "N")]
    load_cpu: Option<u32>,
    /// Niceness of that load: 10 has it yield to the bench, as Jarvis's
    /// voice threads would run above other programs (Unix only).
    #[arg(long, default_value_t = 0, requires = "load_cpu",
          value_parser = clap::value_parser!(u32).range(0..=19))]
    load_nice: u32,
}

#[derive(Debug, clap::Args)]
struct IdleArgs {
    /// A 16 kHz mono WAV file the microphone plays in a loop.
    #[arg(long)]
    recording: PathBuf,
    /// The microphone's rate: the recording is brought to it, and the
    /// capture resamples it back to 16 kHz, as it would a real microphone.
    #[arg(long, default_value_t = 48_000)]
    mic_rate: u32,
    /// Silero VAD v6.3 model (`silero_vad.onnx`).
    #[arg(long)]
    vad_model: PathBuf,
    /// sherpa-onnx keyword spotting model folder.
    #[arg(
        long,
        required_unless_present = "wake_models",
        conflicts_with = "wake_models"
    )]
    kws_model: Option<PathBuf>,
    /// A models folder holding `jarvis-wakeword-features/` and
    /// `jarvis-wakeword/`: Jarvis's openWakeWord instead of the spotter.
    #[arg(long)]
    wake_models: Option<PathBuf>,
    /// A folder holding the user's `jarvis-verifier.onnx` (JAR-130): it
    /// judges after the classifier of `--wake-models`, as in the app.
    #[arg(long, requires = "wake_models")]
    wake_verifier: Option<PathBuf>,
    /// The keywords, in sherpa-onnx's `keywords.txt` format.
    #[arg(long, default_value = "▁HE Y ▁JA R VI S @HEY_JARVIS")]
    keywords: String,
    /// Threads of the keyword spotter.
    #[arg(long, default_value_t = 1)]
    kws_threads: u16,
    /// When the wake word listens.
    #[arg(long, value_enum, default_value_t = WakeGate::Always)]
    gate: WakeGate,
    /// Length of the measure, in seconds.
    #[arg(long, default_value_t = 600)]
    seconds: u64,
    /// How often the loop reads the capture, in milliseconds: one speech
    /// detector frame by default.
    #[arg(long, default_value_t = 32)]
    read_ms: u64,
    #[command(flatten)]
    load: LoadArgs,
    /// Folder of the reports.
    #[arg(long)]
    out: PathBuf,
}

#[derive(Debug, clap::Args)]
struct StopArgs {
    /// Answers to speak: one JSON object per line (`lang`, `sentences`).
    #[arg(long)]
    answers: PathBuf,
    /// A VITS voice folder for sherpa-onnx (Coqui CSS10 for French); a
    /// fake voice of known cost without it.
    #[arg(long)]
    voice_model: Option<PathBuf>,
    /// The voice's language: only the answers in it are spoken.
    #[arg(long, value_parser = crate::tts::parse_lang, default_value = "fr")]
    lang: Lang,
    /// Inference threads of the voice.
    #[arg(long, default_value_t = 2)]
    threads: u32,
    /// Stops measured.
    #[arg(long, default_value_t = 100)]
    trials: usize,
    /// Earliest stop after an answer's first sound, in milliseconds.
    #[arg(long, default_value_t = 300)]
    earliest_ms: u64,
    /// Latest stop after an answer's first sound, in milliseconds.
    #[arg(long, default_value_t = 3_000)]
    latest_ms: u64,
    /// Buffer between the output and the device, in milliseconds: two
    /// device periods by default.
    #[arg(long, default_value_t = 20)]
    device_buffer_ms: u64,
    #[command(flatten)]
    load: LoadArgs,
    /// Folder of the reports.
    #[arg(long)]
    out: PathBuf,
}

/// Runs `jarvis-bench chain`.
///
/// # Errors
///
/// When an input cannot be read, a model cannot be loaded, the load fails,
/// the measure fails or the report cannot be written.
pub fn run(args: &ChainArgs) -> anyhow::Result<()> {
    match &args.command {
        ChainCommand::Idle(args) => idle(args),
        ChainCommand::Stop(args) => stop_command(args),
        ChainCommand::Takes(args) => takes_command(args),
    }
}

fn takes_command(args: &TakesArgs) -> anyhow::Result<()> {
    let files = Oww::files(&args.wake_models, args.wake_verifier.as_deref());
    let info = Oww::info(&files);
    if let Some(path) = files.verifier.as_ref().filter(|path| !path.is_file()) {
        anyhow::bail!("no verifier at {}", path.display());
    }
    let mut model = jarvis_voice::OpenWakeWord::open(&files)?;
    let report = takes::measure(&mut model, &args.takes, info.model)?;
    std::fs::create_dir_all(&args.out)
        .with_context(|| format!("reports folder {}", args.out.display()))?;
    let name = if report.verified {
        "takes-verified"
    } else {
        "takes-model"
    };
    let json = args.out.join(format!("{name}.json"));
    std::fs::write(&json, serde_json::to_string_pretty(&report)?)
        .with_context(|| format!("report {}", json.display()))?;
    let md = args.out.join(format!("{name}.md"));
    std::fs::write(&md, takes::markdown(&report))
        .with_context(|| format!("report {}", md.display()))?;
    tracing::info!(report = %md.display(), "takes measured");
    Ok(())
}

fn idle(args: &IdleArgs) -> anyhow::Result<()> {
    let recording = crate::wav::read(&args.recording)
        .with_context(|| format!("recording {}", args.recording.display()))?;
    let format = StreamFormat {
        sample_rate: args.mic_rate,
        channels: 1,
    };
    let microphone = PacedMicrophone::new(to_rate(&recording, args.mic_rate), format)?;
    std::fs::create_dir_all(&args.out)
        .with_context(|| format!("reports folder {}", args.out.display()))?;

    let source = SourceInfo {
        recording: crate::engines::model_name(&args.recording),
        sample_rate: args.mic_rate,
        channels: 1,
    };
    // Loaded before the measure: ENF-02 is about listening, not starting.
    let (mut wake, wake_info): (Box<dyn listen::WakeWord>, _) =
        match (&args.wake_models, &args.kws_model) {
            (Some(models), _) => {
                let files = Oww::files(models, args.wake_verifier.as_deref());
                (Box::new(Oww::open(&files)?), Oww::info(&files))
            }
            (None, Some(model_dir)) => {
                let settings = SpotterSettings {
                    model_dir: model_dir.clone(),
                    keywords: args.keywords.clone(),
                    threads: args.kws_threads,
                };
                (
                    Box::new(Spotter::open(&settings)?),
                    Spotter::info(&settings),
                )
            }
            (None, None) => anyhow::bail!("--kws-model or --wake-models"),
        };
    let vad = SileroVad::open(&args.vad_model, &VAD_SETTINGS)?;
    let mut detector = SpeechDetector::new(
        vad,
        &SpeechDetectorSettings {
            history: PRE_SPEECH + VAD_SETTINGS.max_speech + Duration::from_secs(2),
            pre_speech: PRE_SPEECH,
        },
    )?;
    let (load, machine, date, resources, stats) = measure(&args.load, || {
        let mut capture = AudioCapture::start(
            &microphone,
            &CaptureSettings {
                device: None,
                buffer: Duration::from_secs(1),
            },
        )?;
        Ok(listen::listen(
            &mut capture,
            &mut detector,
            wake.as_mut(),
            args.gate,
            Duration::from_secs(args.seconds),
            Duration::from_millis(args.read_ms),
        )?)
    })?;
    let report = IdleReport {
        date,
        source,
        detector: format!(
            "Silero VAD ({}), ADR-0033's settings: threshold {}, min_speech {} ms, \
             min_silence {} ms, max_speech {} s, {} thread, pre_speech {} ms",
            crate::engines::model_name(&args.vad_model),
            VAD_SETTINGS.threshold,
            VAD_SETTINGS.min_speech.as_millis(),
            VAD_SETTINGS.min_silence.as_millis(),
            VAD_SETTINGS.max_speech.as_secs(),
            VAD_SETTINGS.threads,
            PRE_SPEECH.as_millis()
        ),
        wake: wake_info,
        gate: args.gate,
        read_ms: args.read_ms,
        machine,
        load,
        resources,
        stats,
    };
    let (json, markdown) = report.write(&args.out)?;
    tracing::info!(json = %json.display(), markdown = %markdown.display(), "report written");
    Ok(())
}

fn stop_command(args: &StopArgs) -> anyhow::Result<()> {
    let answers: Vec<_> = crate::tts::answers::load(&args.answers)
        .with_context(|| format!("answers {}", args.answers.display()))?
        .into_iter()
        .filter(|answer| answer.lang == args.lang)
        .collect();
    anyhow::ensure!(!answers.is_empty(), "no answer in {:?}", args.lang);
    anyhow::ensure!(
        args.earliest_ms <= args.latest_ms,
        "--earliest-ms must not be after --latest-ms"
    );
    let plan = StopPlan {
        trials: args.trials,
        earliest: Duration::from_millis(args.earliest_ms),
        latest: Duration::from_millis(args.latest_ms),
        device_buffer: Duration::from_millis(args.device_buffer_ms),
        timeout: Duration::from_secs(60),
    };
    std::fs::create_dir_all(&args.out)
        .with_context(|| format!("reports folder {}", args.out.display()))?;

    // Loaded and warmed up before the measure, which then counts the
    // answers only; the warm-up also gives the device its rate.
    let (mut voice, engine) = open_voice(args)?;
    let warm_up = answers
        .first()
        .and_then(|answer| answer.sentences.first())
        .context("an answer without sentences")?;
    let sample_rate = voice.synthesize(warm_up, args.lang)?.sample_rate;
    let settings = SpeakerSettings {
        min_sentence_chars: 0,
    };
    let (load, machine, date, resources, run) = measure(&args.load, || {
        Ok(stop::measure_stops(
            voice,
            sample_rate,
            &answers,
            &settings,
            &plan,
        )?)
    })?;
    let report = StopReport {
        date,
        engine,
        sample_rate,
        device_buffer_ms: args.device_buffer_ms,
        stop_window_seconds: (plan.earliest.as_secs_f64(), plan.latest.as_secs_f64()),
        machine,
        load,
        resources,
        underruns: run.underruns,
        trials: run.trials,
    };
    let (json, markdown) = report.write(&args.out)?;
    tracing::info!(json = %json.display(), markdown = %markdown.display(), "report written");
    Ok(())
}

/// The voice of `args`: Coqui's VITS voice through sherpa-onnx, or a fake
/// one that costs 50 ms plus 2 ms per character and sounds 60 ms per
/// character.
fn open_voice(args: &StopArgs) -> anyhow::Result<(Box<dyn TtsEngine>, EngineInfo)> {
    let Some(dir) = &args.voice_model else {
        let fake = FakeVoice::new(
            Duration::from_millis(50),
            Duration::from_millis(2),
            Duration::from_millis(60),
        )
        .with_level(0.25);
        let info = EngineInfo {
            name: "fake".to_owned(),
            model: format!("fake, {FAKE_SAMPLE_RATE} Hz"),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            threads: args.threads,
        };
        return Ok((Box::new(fake), info));
    };
    let settings = SherpaSettings {
        model_dir: dir.clone(),
        model: Model::Vits {
            voice: (args.lang, 0),
        },
        threads: args.threads,
        steps: 1,
    };
    Ok((
        Box::new(SherpaTts::load(&settings)?),
        SherpaTts::info(&settings),
    ))
}

/// Runs `work` under the background load of `args`, with the process's
/// resources sampled from before it to after it: the load, the machine,
/// the date, the resources and `work`'s result.
fn measure<T>(
    args: &LoadArgs,
    work: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<(Load, Machine, String, ResourceStats, T)> {
    let background = args
        .load_cpu
        .map(|workers| BackgroundLoad::stress_ng_niced(workers, args.load_nice))
        .transpose()?;
    let load = background.as_ref().map_or(Load::Idle, |b| b.load().clone());
    let machine = Machine::current();
    let date = jiff::Timestamp::now()
        .round(jiff::Unit::Second)?
        .to_string();
    tracing::info!(?load, "measuring");
    // On an error, the load's drop stops it.
    let monitor = ResourceMonitor::start(Duration::from_secs(1))?;
    let result = work();
    let resources = monitor.stop();
    let stopped = background.map(BackgroundLoad::stop).transpose();
    // The work's error first, as it says why the measure failed.
    let result = match result {
        Ok(result) => result,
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
    Ok((load, machine, date, resources, result))
}

/// `samples` at 16 kHz brought to `rate` by linear interpolation: the
/// microphone's native rate, which the capture resamples back.
fn to_rate(samples: &[f32], rate: u32) -> Vec<f32> {
    let from = jarvis_voice::SAMPLE_RATE;
    if rate == from || samples.is_empty() {
        return samples.to_vec();
    }
    let len = samples.len() as u64 * u64::from(rate) / u64::from(from);
    (0..len)
        .map(|i| {
            #[expect(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "positions in a recording of minutes"
            )]
            {
                let position = i as f64 * f64::from(from) / f64::from(rate);
                let index = position as usize;
                let next = samples.get(index + 1).unwrap_or(&samples[index]);
                let fraction = (position - index as f64) as f32;
                samples[index] + (next - samples[index]) * fraction
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_is_brought_to_the_microphone_rate() {
        let ramp = [0.0, 0.3, 0.6];
        let up = to_rate(&ramp, 48_000);
        assert_eq!(up.len(), 9);
        let expected = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.6, 0.6];
        for (got, want) in up.iter().zip(expected) {
            assert!((got - want).abs() < 1e-6, "{up:?}");
        }
        assert_eq!(to_rate(&ramp, 16_000), ramp);
    }
}
