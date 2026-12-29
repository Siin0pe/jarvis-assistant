//! The listening bench on a person's own recordings: each WAV file of a
//! recording session replayed into the listening chain Jarvis runs
//! (`jarvis_voice::OfflineListening`: Silero, Nemotron, the wake on the
//! name in the transcript, the second pass of the medium and heavy
//! models), at rest and in a conversation, scored against its
//! `labels.jsonl`. A trap's sentence is also replayed at rest up to its
//! middle, then in a conversation, as when the shortcut opens one while
//! the user speaks. With `--played`, each trap's sentence is said over a
//! voice standing for Jarvis's, cleaned by the echo canceller: the user
//! cutting Jarvis and going on ([`over_voice`]), while room recordings over
//! that voice and the voice alone count wrong cuts, and stop traps that fail
//! to cut him count missed stops. Each recording's replay in
//! a conversation, a silent turn running, counts the stops heard: missed on a sentence that opens
//! on one, wrong on any other.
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
pub mod over_voice;
pub mod report;
pub mod score;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use jarvis_protocol::{Lang, RecognitionModel, TurnId, VoiceEvent};
use jarvis_voice::{
    FRAME_SAMPLES, Listen, OfflineListening, SystemVoice, VoiceParts, opens_on_stop,
};

use crate::machine::Machine;
use crate::wav;
use labels::{Clip, Section};
use report::{ModelRun, RecordingsReport};
use score::{ClipRun, Opened, Tally};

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
    /// A 16 kHz mono WAV file of a voice standing for Jarvis's: each
    /// trap's sentence is also said over it.
    #[arg(long)]
    pub played: Option<PathBuf>,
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
        runs.push(run_model(
            &args.models,
            recognition.into(),
            &sessions,
            args.played.as_deref(),
        )?);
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
    voice_over: Option<&std::path::Path>,
) -> anyhow::Result<ModelRun> {
    let parts = SystemVoice::new(
        models,
        Arc::new(jarvis_models::ManifestVoiceModels::bundled(models)),
    )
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
    let voice = match voice_over {
        Some(path) => {
            let jarvis = wav::read(path).context("the voice played over the traps")?;
            let text = player
                .play(&mut listening, &jarvis, |_| Listen::Requests)
                .into_iter()
                .filter_map(|(_, event)| match event {
                    VoiceEvent::Final { text, .. } => Some(text),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join(" ");
            Some(over_voice::Voice::new(jarvis, text))
        }
        None => None,
    };
    let mut tallies = Vec::new();
    for session in sessions {
        let mut tally = Tally::default();
        for clip in session {
            let samples = wav::read(&clip.path)
                .with_context(|| format!("a recording of section {:?}", clip.section))?;
            let wakes = player
                .play(&mut listening, &samples, |_| Listen::Names)
                .into_iter()
                .filter(|(_, event)| *event == VoiceEvent::Wake)
                .map(|(at, _)| at)
                .collect();
            // The series too: a stop heard in it is a wrong one. A turn
            // runs, silent, so a stop may be told ahead of its transcript.
            listening.turn_started(&TurnId::new("thinking"));
            let requests = player.play(&mut listening, &samples, |_| Listen::Requests);
            let stop = stop_heard(&requests);
            let replayed = (clip.section != Section::Series).then_some(requests);
            let opened = (clip.section == Section::Trap).then(|| {
                let middle = samples.len() / 2;
                let events = player.play(&mut listening, &samples, |at| {
                    if at < middle {
                        Listen::Names
                    } else {
                        Listen::Requests
                    }
                });
                Opened::of(&events, wav::seconds(middle))
            });
            let over = voice.as_ref().and_then(|voice| match clip.section {
                Section::Trap => Some(over_voice::replay(&mut listening, voice, &samples)),
                Section::Ambient => Some(over_voice::without_user(&mut listening, voice, &samples)),
                Section::Series | Section::SeriesClip => None,
            });
            tally.add(
                clip,
                &ClipRun {
                    wakes,
                    stop,
                    starts_per_final: replayed.as_deref().map_or_default(starts_per_final),
                    conversation: replayed.map(|events| {
                        events
                            .into_iter()
                            .filter_map(|(_, event)| match event {
                                VoiceEvent::Final { text, .. } => Some(text),
                                _ => None,
                            })
                            .collect()
                    }),
                    opened,
                    over,
                },
                wav::seconds(samples.len()),
            );
        }
        tallies.push(tally);
    }
    // Replayed after the sessions so its echo filter tail cannot reach the
    // first clip when `player.fed` is still shorter than the tail.
    let over_voice_alone_cut = voice
        .as_ref()
        .map(|voice| over_voice::without_user(&mut listening, voice, &[]).barged);
    Ok(ModelRun {
        recognition,
        load_s,
        audio_s: wav::seconds(player.fed),
        busy_s: player.busy.as_secs_f64(),
        over_voice_alone_cut,
        sessions: tallies,
    })
}

/// Whether a stop was heard among `events`: told ahead of its transcript, or
/// a transcript that opens on one.
fn stop_heard(events: &[(f64, VoiceEvent)]) -> bool {
    events.iter().any(|(_, event)| match event {
        VoiceEvent::StopHeard { .. } => true,
        VoiceEvent::Final { text, .. } => opens_on_stop(text),
        _ => false,
    })
}

/// How many speech starts came before each transcript, since the one
/// before it: more than one when the detector started again inside the
/// recognizer's utterance, after a pause.
fn starts_per_final(events: &[(f64, VoiceEvent)]) -> Vec<usize> {
    let mut starts = 0;
    let mut counts = Vec::new();
    for (_, event) in events {
        match event {
            VoiceEvent::SpeechStart => starts += 1,
            VoiceEvent::Final { .. } => counts.push(std::mem::take(&mut starts)),
            _ => {}
        }
    }
    counts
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
    /// Plays `samples` then [`PAD`] of silence, each block heard as
    /// `listen` says from the sample it starts at: each event with its time
    /// in the recording, in seconds, at the end of the block that gave it.
    fn play(
        &mut self,
        listening: &mut OfflineListening,
        samples: &[f32],
        listen: impl Fn(usize) -> Listen,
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
            let heard = listen(at);
            at += block.len();
            let audio_ms = u64::try_from(start + at)
                .unwrap_or(u64::MAX)
                .saturating_mul(1_000)
                / u64::from(wav::SAMPLE_RATE);
            let now = started + Duration::from_millis(audio_ms);
            let calling = Instant::now();
            listening.read(block, audio_ms, now, heard, &mut out);
            self.busy += calling.elapsed();
            events.extend(out.drain(..).map(|event| (wav::seconds(at), event)));
        }
        self.fed += at;
        events
    }
}
