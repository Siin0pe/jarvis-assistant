//! The speech detection bench (JAR-84): Silero VAD v5 and v6, and TEN VAD
//! as a reference, read in 32 ms frames with their hysteresis (spec §6.1).
//!
//! - [`timeline`]: a recording read frame by frame by a
//!   [`jarvis_voice::Vad`], each frame timed.
//! - [`score`]: when each utterance's start and end were heard, what was
//!   missed or cut, and what noise triggered.
//! - [`mix`]: speech with noise under it, at a signal-to-noise ratio.
//! - [`engine`]: the detectors (Silero through `jarvis_voice::SileroVad`,
//!   the code Jarvis runs; TEN VAD, kept out of Jarvis by its license).
//! - [`report`]: JSON and Markdown.

pub mod engine;
pub mod mix;
pub mod report;
pub mod score;
mod ten;
pub mod timeline;

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context as _;

use crate::corpus::{self, Recording};
use crate::load::{BackgroundLoad, Load};
use crate::machine::Machine;
use crate::metrics::resources::ResourceMonitor;
use crate::replay::{Clock, Pace, SystemClock};
use engine::{DetectorSettings, Engine};
use report::{SetKind, SetResult, SettingsReport, ThresholdRun, Timing, VadReport};
use score::{SpeechCounts, SpeechSummary, score_noise, score_speech};
use timeline::detect;

/// Arguments of `jarvis-bench vad`.
#[derive(Debug, clap::Args)]
pub struct VadArgs {
    /// Detector that reads the model.
    #[arg(long, value_enum)]
    pub engine: Engine,
    /// The model file (`.onnx`).
    #[arg(long)]
    pub model: PathBuf,
    /// Name of the model in the report and its file name (`silero-v6`).
    #[arg(long)]
    pub name: String,
    /// Corpus folder: `reference.jsonl` and its WAV files. Repeat for
    /// several.
    #[arg(long, required = true)]
    pub corpus: Vec<PathBuf>,
    /// Folder of 16 kHz mono WAV files with no speech to detect (keyboard,
    /// music, television): each is read alone, then under each corpus.
    #[arg(long)]
    pub noise: Option<PathBuf>,
    /// Speech-to-noise ratios of the mixed sets, in dB.
    #[arg(long, value_delimiter = ',', default_value = "10")]
    pub snr_db: Vec<f64>,
    /// Speech probability thresholds, one run each.
    #[arg(long, value_delimiter = ',', default_value = "0.5")]
    pub thresholds: Vec<f32>,
    /// Shortest speech, in milliseconds. Default: sherpa-onnx's
    /// (`silero-vad-model-config.h`, v2.0.3).
    #[arg(long, default_value_t = 250)]
    pub min_speech_ms: u64,
    /// Silence that ends speech, in milliseconds. Default: sherpa-onnx's.
    #[arg(long, default_value_t = 500)]
    pub min_silence_ms: u64,
    /// Longest speech, in seconds. Default: sherpa-onnx's.
    #[arg(long, default_value_t = 20)]
    pub max_speech_s: u64,
    /// Threads of ONNX Runtime.
    #[arg(long, default_value_t = 1)]
    pub threads: u16,
    /// Gives each frame when a microphone would (real time), for the CPU
    /// of a detector listening; otherwise as fast as it reads them.
    #[arg(long)]
    pub paced: bool,
    /// Runs `stress-ng --cpu <N>` during the measure, then stops it.
    #[arg(long, value_name = "N")]
    pub load_cpu: Option<u32>,
    /// Niceness of that load: 10 has it yield to the bench, as Jarvis's
    /// voice threads would run above other programs (Unix only).
    #[arg(long, default_value_t = 0, requires = "load_cpu",
          value_parser = clap::value_parser!(u32).range(0..=19))]
    pub load_nice: u32,
    /// Folder of the reports.
    #[arg(long)]
    pub out: PathBuf,
}

/// A recording's audio, borrowed or mixed, and its utterances as
/// `(start, end)` in seconds.
type Audio<'a> = (Cow<'a, [f32]>, Vec<(f64, f64)>);

/// A corpus loaded, with its name.
struct Corpus {
    name: String,
    recordings: Vec<Recording>,
}

/// A noise recording loaded, with its name.
struct Noise {
    name: String,
    samples: Vec<f32>,
}

/// Runs `jarvis-bench vad`.
///
/// # Errors
///
/// When an input cannot be read, the model cannot be loaded, the load
/// fails, or the report cannot be written.
pub fn run(args: &VadArgs) -> anyhow::Result<()> {
    check_name(&args.name)?;
    if let Some(snr) = args.snr_db.iter().find(|snr| !snr.is_finite()) {
        anyhow::bail!("--snr-db must be finite, got {snr}");
    }
    let corpora = args
        .corpus
        .iter()
        .map(|dir| {
            let recordings =
                corpus::load(dir).with_context(|| format!("corpus {}", dir.display()))?;
            Ok(Corpus {
                name: folder_name(dir)?,
                recordings,
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    let noises = args
        .noise
        .as_deref()
        .map(load_noises)
        .transpose()?
        .unwrap_or_default();
    let base = DetectorSettings {
        threshold: 0.5,
        min_silence: Duration::from_millis(args.min_silence_ms),
        min_speech: Duration::from_millis(args.min_speech_ms),
        max_speech: Duration::from_secs(args.max_speech_s),
        threads: args.threads,
    };
    // Every setting is checked before the measure starts.
    let settings: Vec<DetectorSettings> = args
        .thresholds
        .iter()
        .map(|&threshold| DetectorSettings {
            threshold,
            ..base.clone()
        })
        .collect();
    for s in &settings {
        drop(engine::open(args.engine, &args.model, s)?);
    }
    std::fs::create_dir_all(&args.out)
        .with_context(|| format!("reports folder {}", args.out.display()))?;
    let pace = if args.paced {
        Pace::Paced { speed: 1.0 }
    } else {
        Pace::Unpaced
    };

    let background = args
        .load_cpu
        .map(|workers| BackgroundLoad::stress_ng_niced(workers, args.load_nice))
        .transpose()?;
    let load = background.as_ref().map_or(Load::Idle, |b| b.load().clone());
    let machine = Machine::current();
    let date = jiff::Timestamp::now()
        .round(jiff::Unit::Second)?
        .to_string();
    tracing::info!(model = %args.name, ?load, "measuring");
    let monitor = ResourceMonitor::start(Duration::from_millis(500))?;
    let clock = SystemClock::start();
    let measured = settings
        .iter()
        .map(|s| run_threshold(args, s, &corpora, &noises, pace, &clock))
        .collect::<anyhow::Result<Vec<_>>>();
    let resources = monitor.stop();
    let stopped = background.map(BackgroundLoad::stop).transpose();
    let measured = measured?;
    let resources = resources?;
    stopped?;

    let compute: Vec<Duration> = measured
        .iter()
        .flat_map(|(_, c)| c.iter().copied())
        .collect();
    let report = VadReport {
        date,
        name: args.name.clone(),
        engine: args.engine,
        excluded: args.engine.excluded().map(str::to_owned),
        model: args
            .model
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        sherpa_onnx: sherpa_onnx::version().to_owned(),
        machine,
        load,
        pace,
        settings: SettingsReport {
            min_silence_ms: args.min_silence_ms,
            min_speech_ms: args.min_speech_ms,
            max_speech_s: args.max_speech_s,
            threads: args.threads,
        },
        timing: Timing::of(&compute),
        runs: measured.into_iter().map(|(run, _)| run).collect(),
        resources,
    };
    let (json, markdown) = report.write(&args.out)?;
    tracing::info!(json = %json.display(), markdown = %markdown.display(), "report written");
    Ok(())
}

/// Every set at one threshold, and the time of each frame.
fn run_threshold(
    args: &VadArgs,
    settings: &DetectorSettings,
    corpora: &[Corpus],
    noises: &[Noise],
    pace: Pace,
    clock: &dyn Clock,
) -> anyhow::Result<(ThresholdRun, Vec<Duration>)> {
    let mut vad = engine::open(args.engine, &args.model, settings)?;
    let mut compute = Vec::new();
    let mut sets = Vec::new();
    let mut read_speech =
        |name: &str, kind: SetKind, samples: &mut dyn Iterator<Item = (&str, Audio<'_>)>| {
            let mut counts = SpeechCounts::default();
            let mut seconds = 0.0;
            for (recording, (audio, utterances)) in samples {
                let timeline = detect(vad.as_mut(), &audio, pace, clock);
                seconds += timeline.seconds();
                counts.add(score_speech(recording, &timeline, &utterances));
                compute.extend(timeline.compute);
            }
            SetResult {
                name: name.to_owned(),
                kind,
                audio_seconds: seconds,
                speech: Some(SpeechSummary::from(&counts)),
                noise: None,
            }
        };
    for corpus in corpora {
        let mut clean = corpus.recordings.iter().map(|r| {
            (
                r.name.as_str(),
                (Cow::Borrowed(r.samples.as_slice()), bounds(r)),
            )
        });
        sets.push(read_speech(&corpus.name, SetKind::Speech, &mut clean));
        for noise in noises {
            for &snr_db in &args.snr_db {
                let mut mixed = corpus.recordings.iter().map(|r| {
                    let utterances = bounds(r);
                    let audio = mix::mix(&r.samples, &noise.samples, &utterances, snr_db);
                    (r.name.as_str(), (Cow::Owned(audio), utterances))
                });
                let kind = SetKind::Mixed {
                    noise: noise.name.clone(),
                    snr_db,
                };
                sets.push(read_speech(&corpus.name, kind, &mut mixed));
            }
        }
    }
    for noise in noises {
        let timeline = detect(vad.as_mut(), &noise.samples, pace, clock);
        let counts = score_noise(&timeline);
        compute.extend(timeline.compute);
        sets.push(SetResult {
            name: noise.name.clone(),
            kind: SetKind::Noise,
            audio_seconds: counts.audio_seconds,
            speech: None,
            noise: Some(counts),
        });
    }
    tracing::info!(threshold = settings.threshold, "threshold measured");
    Ok((
        ThresholdRun {
            threshold: settings.threshold,
            sets,
        },
        compute,
    ))
}

/// Refuses a model name that cannot be part of a file name on every
/// system: the report's files are named after it.
fn check_name(name: &str) -> anyhow::Result<()> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.';
    anyhow::ensure!(
        !name.is_empty() && !name.starts_with('.') && name.chars().all(allowed),
        "--name must be letters, digits, `-`, `_` or `.`, not starting with `.`: {name:?}"
    );
    Ok(())
}

/// The utterances of a recording as `(start, end)` in seconds.
fn bounds(recording: &Recording) -> Vec<(f64, f64)> {
    recording
        .utterances
        .iter()
        .map(|u| (u.start, u.end))
        .collect()
}

/// Every `.wav` of `dir`, by name.
fn load_noises(dir: &Path) -> anyhow::Result<Vec<Noise>> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("noise folder {}", dir.display()))?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    paths.retain(|p| p.extension().is_some_and(|e| e == "wav"));
    paths.sort();
    anyhow::ensure!(
        !paths.is_empty(),
        "no .wav in the noise folder {}",
        dir.display()
    );
    paths
        .iter()
        .map(|path| {
            let samples =
                crate::wav::read(path).with_context(|| format!("noise {}", path.display()))?;
            let name = path
                .file_stem()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            Ok(Noise { name, samples })
        })
        .collect()
}

/// Name of a folder, for the report.
fn folder_name(dir: &Path) -> anyhow::Result<String> {
    let dir = dir
        .canonicalize()
        .with_context(|| format!("folder {}", dir.display()))?;
    let name = dir.file_name().context("the folder has no name")?;
    Ok(name.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::check_name;

    #[test]
    fn a_name_that_is_not_a_plain_file_name_is_refused() {
        for name in ["silero-v6", "ten_0.5", "v5.1.2"] {
            assert!(check_name(name).is_ok(), "{name}");
        }
        for name in ["", "../silero", "a/b", "a\\b", "v6:test", ".hidden", "é"] {
            assert!(check_name(name).is_err(), "{name}");
        }
    }
}
