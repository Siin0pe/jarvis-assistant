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
use engine::Engine;
use jarvis_voice::{SileroVadSettings, Vad};
use mix::Noise;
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

/// A corpus loaded, with its name.
struct Corpus {
    name: String,
    recordings: Vec<Recording>,
}

/// A noise recording loaded, with its name.
struct NamedNoise {
    name: String,
    noise: Noise,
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
    let (corpora, noises) = load_inputs(args)?;
    let settings: Vec<SileroVadSettings> = args
        .thresholds
        .iter()
        .map(|&threshold| SileroVadSettings {
            threshold,
            min_silence: Duration::from_millis(args.min_silence_ms),
            min_speech: Duration::from_millis(args.min_speech_ms),
            max_speech: Duration::from_secs(args.max_speech_s),
            threads: args.threads,
        })
        .collect();
    // Every setting is checked, and every detector loaded, before the
    // measure starts.
    let mut vads = settings
        .iter()
        .map(|s| engine::open(args.engine, &args.model, s))
        .collect::<Result<Vec<_>, _>>()?;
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
    let mut compute = Vec::new();
    let sets = measure(
        args,
        &mut vads,
        &corpora,
        &noises,
        &Reading {
            pace,
            clock: &clock,
        },
        &mut compute,
    );
    let resources = monitor.stop();
    let stopped = background.map(BackgroundLoad::stop).transpose();
    let resources = resources?;
    stopped?;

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
        runs: settings
            .iter()
            .zip(sets)
            .map(|(s, sets)| ThresholdRun {
                threshold: s.threshold,
                sets,
            })
            .collect(),
        resources,
    };
    let (json, markdown) = report.write(&args.out)?;
    tracing::info!(json = %json.display(), markdown = %markdown.display(), "report written");
    Ok(())
}

/// The corpora and the noises of `args`, loaded.
fn load_inputs(args: &VadArgs) -> anyhow::Result<(Vec<Corpus>, Vec<NamedNoise>)> {
    let corpora = args
        .corpus
        .iter()
        .map(|dir| {
            let recordings =
                corpus::load(dir).with_context(|| format!("corpus {}", dir.display()))?;
            Ok(Corpus {
                name: corpus::name(dir).with_context(|| format!("corpus {}", dir.display()))?,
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
    Ok((corpora, noises))
}

/// How frames are given to the detectors.
struct Reading<'a> {
    pace: Pace,
    clock: &'a dyn Clock,
}

/// Every set, read by each detector of `vads` (one per threshold): each
/// recording is loaded or mixed once and read by all of them. Returns the
/// sets of each detector, and pushes the time of each frame to `compute`.
fn measure(
    args: &VadArgs,
    vads: &mut [Box<dyn Vad>],
    corpora: &[Corpus],
    noises: &[NamedNoise],
    reading: &Reading<'_>,
    compute: &mut Vec<Duration>,
) -> Vec<Vec<SetResult>> {
    let mut sets: Vec<Vec<SetResult>> = vads.iter().map(|_| Vec::new()).collect();
    let mut push = |results: Vec<SetResult>| {
        for (set, result) in sets.iter_mut().zip(results) {
            set.push(result);
        }
    };
    for corpus in corpora {
        push(read_speech(vads, corpus, None, reading, compute));
        for noise in noises {
            for &snr_db in &args.snr_db {
                let mixed = Some((noise, snr_db));
                push(read_speech(vads, corpus, mixed, reading, compute));
            }
        }
    }
    for noise in noises {
        let results = vads
            .iter_mut()
            .map(|vad| {
                let timeline = detect(
                    vad.as_mut(),
                    noise.noise.samples(),
                    reading.pace,
                    reading.clock,
                );
                compute.extend(&timeline.compute);
                let counts = score_noise(&timeline);
                SetResult {
                    name: noise.name.clone(),
                    kind: SetKind::Noise,
                    audio_seconds: counts.audio_seconds,
                    speech: None,
                    noise: Some(counts),
                }
            })
            .collect();
        push(results);
        tracing::info!(set = %noise.name, "noise measured");
    }
    sets
}

/// `corpus`, clean or mixed with a noise at a ratio in dB, read by each
/// detector of `vads`: one result per detector.
fn read_speech(
    vads: &mut [Box<dyn Vad>],
    corpus: &Corpus,
    noise: Option<(&NamedNoise, f64)>,
    reading: &Reading<'_>,
    compute: &mut Vec<Duration>,
) -> Vec<SetResult> {
    let mut counts: Vec<SpeechCounts> = vads.iter().map(|_| SpeechCounts::default()).collect();
    let mut seconds = 0.0;
    for recording in &corpus.recordings {
        let utterances = recording.bounds();
        let audio = match noise {
            None => Cow::Borrowed(recording.samples.as_slice()),
            Some((noise, snr_db)) => Cow::Owned(mix::mix(
                &recording.samples,
                &utterances,
                &noise.noise,
                snr_db,
            )),
        };
        let mut heard = 0.0;
        for (vad, counts) in vads.iter_mut().zip(&mut counts) {
            let timeline = detect(vad.as_mut(), &audio, reading.pace, reading.clock);
            heard = timeline.seconds();
            counts.add(score_speech(&recording.name, &timeline, &utterances));
            compute.extend(&timeline.compute);
        }
        seconds += heard;
    }
    let kind = noise.map_or(SetKind::Speech, |(noise, snr_db)| SetKind::Mixed {
        noise: noise.name.clone(),
        snr_db,
    });
    tracing::info!(corpus = %corpus.name, ?kind, "set measured");
    counts
        .iter()
        .map(|counts| SetResult {
            name: corpus.name.clone(),
            kind: kind.clone(),
            audio_seconds: seconds,
            speech: Some(SpeechSummary::from(counts)),
            noise: None,
        })
        .collect()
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

/// Every `.wav` of `dir`, by name.
fn load_noises(dir: &Path) -> anyhow::Result<Vec<NamedNoise>> {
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
            Ok(NamedNoise {
                name,
                noise: Noise::new(samples),
            })
        })
        .collect()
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
