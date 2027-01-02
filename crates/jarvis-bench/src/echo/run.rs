//! The `echo` command: one scene per utterance of a corpus, cleaned by the
//! echo canceller, measured, and written as three corpora for the `stt`
//! command (the voice alone, the microphone, the canceller's output).

use std::fmt::Write as _;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use jarvis_voice::CancellerSettings;
use serde::Serialize;

use super::room::Room;
use super::scene::{Mixing, Scene, cancel, erle_db, level_db};
use crate::corpus::{self, REFERENCE_FILE, Recording, Utterance};
use crate::machine::Machine;
use crate::metrics::latency::percentile;
use crate::report::{machine_line, write_both};
use crate::wav::{self, sample_at, seconds};

/// Arguments of `jarvis-bench echo`.
#[derive(Debug, clap::Args)]
pub struct EchoArgs {
    /// Folder of 16 kHz mono WAV files of Jarvis's voice, played in name
    /// order, 0.3 s apart, again and again for as long as a scene lasts.
    #[arg(long)]
    pub played: PathBuf,
    /// Corpus folder of the person's voice: `reference.jsonl` and its WAV
    /// files. Each utterance makes one scene.
    #[arg(long)]
    pub corpus: PathBuf,
    /// Folder of the report and of the corpora `voice/`, `mic/` and `aec/`.
    #[arg(long)]
    pub out: PathBuf,
    /// From a sample of the reference to its first echo, in milliseconds.
    #[arg(long, default_value_t = 80)]
    pub delay_ms: u64,
    /// Reverberation time of the room, in milliseconds.
    #[arg(long, default_value_t = 300)]
    pub rt60_ms: u64,
    /// Power of the voice over the power of the echo, in dB.
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub voice_to_echo_db: f64,
    /// Noise floor of the microphone, in dBFS.
    #[arg(long, default_value_t = -65.0, allow_hyphen_values = true)]
    pub noise_floor_dbfs: f64,
    /// When the person starts speaking over Jarvis, in seconds: after the
    /// first second, where the echo alone is measured.
    #[arg(long, default_value_t = 3.0)]
    pub voice_at: f64,
    /// Barge-in: Jarvis stops this long after the person starts speaking,
    /// in milliseconds, as the orchestrator cuts its answer. Without it,
    /// Jarvis speaks over the whole utterance: the worst case.
    #[arg(long)]
    pub jarvis_stops_after_ms: Option<u64>,
    /// The canceller's tail, in milliseconds.
    #[arg(long, default_value_t = 1_100)]
    pub tail_ms: u64,
    /// Microphone audio read at a time, in milliseconds.
    #[arg(long, default_value_t = 20)]
    pub read_ms: u64,
}

/// Silence around an utterance cut from its recording, in seconds.
const MARGIN: f64 = 0.2;
/// How long Jarvis's echo goes on after the person's utterance, in seconds.
const JARVIS_AFTER: f64 = 0.5;
/// Silence between two of Jarvis's files, in seconds.
const GAP: f64 = 0.3;
/// Silence written after each scene, in seconds: a streaming recognizer
/// decodes its last chunk (1.12 s for Nemotron) only once it has more
/// audio, or once its end of utterance comes; without it, `stt` would lose
/// the last words of every scene.
const SILENCE_AFTER: f64 = 2.0;
/// Where the echo alone is measured: after AEC3's first second.
const CONVERGED: f64 = 1.0;

/// One scene's measures.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneResult {
    /// The scene's file in the three corpora.
    pub audio: String,
    /// Echo return loss enhancement over the echo alone, in dB.
    pub erle_db: f64,
    /// The voice's level after the canceller against the voice alone, over
    /// the utterance, in dB.
    pub voice_kept_db: f64,
    /// The voice's level over the echo alone's, before the canceller, in dB.
    pub voice_over_echo_before_db: f64,
    /// The same after the canceller.
    pub voice_over_echo_after_db: f64,
    /// The canceller's compute time over the scene's length.
    pub real_time_factor: f64,
}

/// One measure of a scene, as a column of the report.
type Measure = fn(&SceneResult) -> f64;

/// The report of a run.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EchoReport {
    /// The machine.
    pub machine: Machine,
    /// The settings, as given on the command line.
    pub settings: String,
    /// One per scene.
    pub scenes: Vec<SceneResult>,
}

/// Runs `jarvis-bench echo`.
///
/// # Errors
///
/// When a file cannot be read or written.
pub fn run(args: &EchoArgs) -> anyhow::Result<()> {
    anyhow::ensure!(
        args.voice_at > CONVERGED,
        "--voice-at must leave AEC3 its first {CONVERGED} s alone with the echo"
    );
    let played = jarvis_voice_of(&args.played)?;
    let recordings = corpus::load(&args.corpus).context("person's voice corpus")?;
    let mixing = Mixing {
        room: Room {
            delay: Duration::from_millis(args.delay_ms),
            rt60: Duration::from_millis(args.rt60_ms),
        },
        voice_to_echo_db: args.voice_to_echo_db,
        noise_floor_dbfs: args.noise_floor_dbfs,
    };
    let settings = CancellerSettings {
        tail: Duration::from_millis(args.tail_ms),
    };
    let read = sample_at(Duration::from_millis(args.read_ms).as_secs_f64()).max(1);
    let voice_at = sample_at(args.voice_at);
    let silence_after = sample_at(SILENCE_AFTER);
    let mut written = Vec::new();
    let kinds = ["voice", "mic", "aec"];
    for kind in kinds {
        std::fs::create_dir_all(args.out.join(kind))?;
    }
    let mut reference = String::new();
    let mut scenes = Vec::new();
    // Jarvis speaks for the whole scene; its echo is computed once, for the
    // longest scene, and each scene takes its start.
    let longest = recordings
        .iter()
        .flat_map(|r| r.utterances.iter().map(|u| window(r, u).len()))
        .max()
        .unwrap_or(0);
    let mut jarvis: Vec<f32> = played
        .iter()
        .copied()
        .cycle()
        .take(voice_at + longest + sample_at(JARVIS_AFTER))
        .collect();
    if let Some(after) = args.jarvis_stops_after_ms {
        jarvis.truncate(voice_at + sample_at(Duration::from_millis(after).as_secs_f64()));
    }
    let jarvis_echo = mixing.room.echo_of(&jarvis);
    let mut index = 0;
    for recording in &recordings {
        for utterance in &recording.utterances {
            index += 1;
            let span = window(recording, utterance);
            let from = span.start;
            let voice = &recording.samples[span];
            // The start of what Jarvis plays, and of its echo: the
            // convolution is causal.
            let length = voice_at + voice.len() + sample_at(JARVIS_AFTER);
            let scene = Scene::with_echo(
                &jarvis[..length.min(jarvis.len())],
                &jarvis_echo[..length.min(jarvis_echo.len())],
                voice,
                voice_at,
                &mixing,
            );
            let started = Instant::now();
            let out = cancel(&scene, &settings, read);
            let compute = started.elapsed();
            let audio = format!("{index:03}.wav");
            for (kind, samples) in kinds.iter().zip([&scene.voice, &scene.mic, &out]) {
                written.clear();
                written.extend_from_slice(samples);
                written.resize(samples.len() + silence_after, 0.0);
                wav::write(&args.out.join(kind).join(&audio), &written)?;
            }
            let shift = seconds(voice_at) - seconds(from);
            let line = serde_json::to_string(&Utterance {
                audio: audio.clone(),
                start: utterance.start + shift,
                end: utterance.end + shift,
                lang: utterance.lang,
                text: utterance.text.clone(),
            })?;
            writeln!(reference, "{line}")?;
            scenes.push(measure(&scene, &out, audio, compute));
        }
    }
    for kind in kinds {
        std::fs::write(args.out.join(kind).join(REFERENCE_FILE), &reference)?;
    }
    let report = EchoReport {
        machine: Machine::current(),
        settings: format!("{args:?}"),
        scenes,
    };
    let (_, path) = write_both(&args.out, "echo-report", &report, &report.markdown())?;
    tracing::info!(report = %path.display(), "echo cancellation bench done");
    Ok(())
}

/// Where an utterance is in its recording, with its margins.
fn window(recording: &Recording, utterance: &Utterance) -> Range<usize> {
    let len = recording.samples.len();
    let to = sample_at(utterance.end + MARGIN).min(len);
    sample_at(utterance.start - MARGIN).min(to)..to
}

/// Jarvis's files, in name order, 0.3 s apart.
fn jarvis_voice_of(dir: &Path) -> anyhow::Result<Vec<f32>> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    files.retain(|path| path.extension().is_some_and(|e| e == "wav"));
    files.sort();
    anyhow::ensure!(!files.is_empty(), "no WAV file in {}", dir.display());
    let mut played = Vec::new();
    for file in files {
        played.extend(wav::read(&file).with_context(|| file.display().to_string())?);
        played.extend(std::iter::repeat_n(0.0, sample_at(GAP)));
    }
    Ok(played)
}

fn measure(scene: &Scene, out: &[f32], audio: String, compute: Duration) -> SceneResult {
    let alone = sample_at(CONVERGED)..scene.voice_span.start;
    // A copy: a range is two bounds, used several times.
    let voice = scene.voice_span.clone();
    SceneResult {
        audio,
        erle_db: erle_db(&scene.mic, out, alone.clone()),
        voice_kept_db: level_db(out, voice.clone(), &scene.voice, voice.clone()),
        voice_over_echo_before_db: level_db(&scene.mic, voice.clone(), &scene.mic, alone.clone()),
        voice_over_echo_after_db: level_db(out, voice, out, alone),
        real_time_factor: compute.as_secs_f64() / seconds(scene.mic.len()),
    }
}

impl EchoReport {
    /// The report in Markdown: medians and extremes, then every scene.
    #[must_use]
    pub fn markdown(&self) -> String {
        let rows: [(&str, Measure); 5] = [
            ("ERLE, echo alone (dB)", |s| s.erle_db),
            ("Voice kept (dB)", |s| s.voice_kept_db),
            ("Voice over echo, before (dB)", |s| {
                s.voice_over_echo_before_db
            }),
            ("Voice over echo, after (dB)", |s| {
                s.voice_over_echo_after_db
            }),
            ("Real-time factor", |s| s.real_time_factor),
        ];
        let mut lines = vec![
            "# Echo cancellation bench\n".to_owned(),
            machine_line(&self.machine),
            format!("- Settings: `{}`\n", self.settings),
            "| Measure | min | median | max |".to_owned(),
            "|---|---|---|---|".to_owned(),
        ];
        for (name, measure) in rows {
            let mut values: Vec<f64> = self.scenes.iter().map(measure).collect();
            values.sort_by(f64::total_cmp);
            if let (Some(min), Some(max)) = (values.first(), values.last()) {
                let median = percentile(&values, 50.0);
                lines.push(format!("| {name} | {min:.3} | {median:.3} | {max:.3} |"));
            }
        }
        lines.push(format!("\n{} scenes.\n", self.scenes.len()));
        lines.join("\n")
    }
}
