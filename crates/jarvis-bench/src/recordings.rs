//! The listening bench on a person's own recordings: each WAV file of a
//! recording session replayed into the listening chain Jarvis runs
//! (`jarvis_voice::OfflineListening`: Silero, Nemotron, the wake on the
//! name in the transcript, the second pass of the medium and heavy
//! models), at rest and in a conversation, scored against its
//! `labels.jsonl`.
//!
//! ```text
//! jarvis-bench recordings --session <dir> --session <dir> --models <models> \
//!     --recognition light,medium,heavy --out reports
//! ```
//!
//! The recordings are a person's voice: the report holds counts and rates
//! only, never a file name, a label or a transcript, and nothing is logged
//! of them.
//!
//! - [`labels`]: a session's `labels.jsonl`.
//! - [`score`]: what each replay tells, and the tallies.
//! - [`report`]: JSON and Markdown.

pub mod labels;
pub mod report;
pub mod score;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use jarvis_protocol::{Lang, RecognitionModel, VoiceEvent};
use jarvis_voice::{FRAME_SAMPLES, Listen, OfflineListening, SystemVoice, VoiceParts};

use crate::machine::Machine;
use crate::wav;
use labels::{Clip, Section};
use report::{ModelRun, RecordingsReport};
use score::{ClipRun, Tally};

/// Silence after each recording, so the endpointer ends its last
/// utterance and the next recording starts in a silence: past the
/// listening thread's longest quiet (the end silence, the detector's
/// delays) with a margin.
pub const PAD: Duration = Duration::from_secs(3);

/// A recognition model of the settings, on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, clap::ValueEnum)]
pub enum Recognition {
    /// Nemotron's stream alone.
    Light,
    /// With Canary 180M Flash as the second pass.
    Medium,
    /// With Parakeet TDT 0.6B v3 as the second pass.
    Heavy,
}

impl From<Recognition> for RecognitionModel {
    fn from(recognition: Recognition) -> Self {
        match recognition {
            Recognition::Light => Self::Light,
            Recognition::Medium => Self::Medium,
            Recognition::Heavy => Self::Heavy,
        }
    }
}

/// Arguments of `jarvis-bench recordings`.
#[derive(Debug, clap::Args)]
pub struct RecordingsArgs {
    /// A recording session's folder: `labels.jsonl` and its 16 kHz mono
    /// WAV files. Repeat for several.
    #[arg(long, required = true)]
    pub session: Vec<PathBuf>,
    /// The models folder, as `jarvis-models fetch --dest` fills it.
    #[arg(long)]
    pub models: PathBuf,
    /// The recognition models to replay with, one run each.
    #[arg(long, value_enum, value_delimiter = ',', default_value = "light")]
    pub recognition: Vec<Recognition>,
    /// Folder of the reports.
    #[arg(long)]
    pub out: PathBuf,
}

/// Runs `jarvis-bench recordings`.
///
/// # Errors
///
/// When a session cannot be read, a model is not installed, or the report
/// cannot be written.
pub fn run(args: &RecordingsArgs) -> anyhow::Result<()> {
    let mut sessions = Vec::new();
    for dir in &args.session {
        sessions.push(labels::read(dir)?);
    }
    let machine = Machine::current();
    let mut runs = Vec::new();
    for &recognition in &args.recognition {
        tracing::info!(?recognition, "replaying the sessions");
        runs.push(run_model(&args.models, recognition.into(), &sessions)?);
    }
    let report = RecordingsReport {
        machine,
        recordings: sessions.iter().map(Vec::len).sum(),
        runs,
    };
    report::write(&args.out, &report)
}

/// Every session replayed with `recognition`.
fn run_model(
    models: &std::path::Path,
    recognition: RecognitionModel,
    sessions: &[Vec<Clip>],
) -> anyhow::Result<ModelRun> {
    let parts = SystemVoice::new(models)
        .listening(recognition)
        .context("listening models")?;
    anyhow::ensure!(
        parts.recognition == recognition,
        "the {recognition:?} recognition model is not installed in the models folder"
    );
    let load = parts
        .recognizer
        .context("no speech recognizer in the listening models")?;
    let loading = Instant::now();
    let engine = load().context("loading the speech recognizer")?;
    let load_s = loading.elapsed().as_secs_f64();
    let mut listening = OfflineListening::new(parts.vad, engine, Lang::Fr)?;
    let mut player = Player::default();
    let mut tallies = Vec::new();
    for session in sessions {
        let mut tally = Tally::default();
        for clip in session {
            let samples = wav::read(&clip.path)
                .with_context(|| format!("a recording of section {:?}", clip.section))?;
            let wakes = player
                .play(&mut listening, &samples, Listen::Names)
                .into_iter()
                .filter(|(_, event)| *event == VoiceEvent::Wake)
                .map(|(at, _)| at)
                .collect();
            let conversation = (clip.section != Section::Series).then(|| {
                player
                    .play(&mut listening, &samples, Listen::Requests)
                    .into_iter()
                    .filter_map(|(_, event)| match event {
                        VoiceEvent::Final { text, .. } => Some(text),
                        _ => None,
                    })
                    .collect()
            });
            tally.add(
                clip,
                &ClipRun {
                    wakes,
                    conversation,
                },
                wav::seconds(samples.len()),
            );
        }
        tallies.push(tally);
    }
    Ok(ModelRun {
        recognition,
        load_s,
        audio_s: wav::seconds(player.fed),
        busy_s: player.busy.as_secs_f64(),
        sessions: tallies,
    })
}

/// Plays recordings into the chain a frame at a time, on a clock of audio
/// time that runs on from one recording to the next.
#[derive(Debug, Default)]
struct Player {
    /// Samples given so far, padding included.
    fed: usize,
    /// Time inside the chain.
    busy: Duration,
}

impl Player {
    /// Plays `samples` then [`PAD`] of silence: each event with its time in
    /// the recording, in seconds, at the end of the block that gave it.
    fn play(
        &mut self,
        listening: &mut OfflineListening,
        samples: &[f32],
        listen: Listen,
    ) -> Vec<(f64, VoiceEvent)> {
        let silence = vec![0.0_f32; wav::sample_at(PAD.as_secs_f64())];
        let start = self.fed;
        let started = Instant::now();
        let mut events = Vec::new();
        let mut out = Vec::new();
        let mut at = 0;
        for block in samples
            .chunks(FRAME_SAMPLES)
            .chain(silence.chunks(FRAME_SAMPLES))
        {
            at += block.len();
            let audio_ms = u64::try_from(start + at)
                .unwrap_or(u64::MAX)
                .saturating_mul(1_000)
                / u64::from(wav::SAMPLE_RATE);
            let now = started + Duration::from_millis(audio_ms);
            let calling = Instant::now();
            listening.read(block, audio_ms, now, listen, &mut out);
            self.busy += calling.elapsed();
            events.extend(out.drain(..).map(|event| (wav::seconds(at), event)));
        }
        self.fed += at;
        events
    }
}
