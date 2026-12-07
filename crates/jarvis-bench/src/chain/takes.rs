//! The wake word on the human's held-out takes (JAR-130): the clips that
//! `scripts/wakeword` `personal` cut and set aside (`takes.jsonl`, split
//! `eval`), scored by Jarvis's [`OpenWakeWord`] as `verifier.evaluate`
//! scores them in Python, so the app's chain, its verifier included, can be
//! checked against the training report's recall, close words and false
//! wakes.
//!
//! Each take streams alone through a reset model, every window scored, as
//! `evaluate` does: a take wakes Jarvis when one score reaches the
//! threshold; a room file counts a wake at a score that reaches it, then
//! none for 16 scores (`train.wake_indices`).

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use jarvis_voice::{OpenWakeWord, WakeModel, WakeSensitivity, WakeStage};
use serde::{Deserialize, Serialize};

use super::openwakeword::Oww;

/// The thresholds `train.py` reports (`THRESHOLDS`).
pub const THRESHOLDS: [f64; 10] = [0.3, 0.5, 0.7, 0.8, 0.9, 0.95, 0.98, 0.99, 0.995, 0.999];

/// Scores after a wake that count no other (`REFRACTORY_VECTORS`, 1.28 s).
const REFRACTORY: usize = 16;

/// Embeddings in a window: a stream of `n` scores spans `n + 15` of them.
const WINDOW: usize = 16;

/// Seconds per score.
const SCORE_SECONDS: f64 = 0.08;

/// One line of `takes.jsonl`, the fields read here.
#[derive(Debug, Deserialize)]
struct Take {
    kept: bool,
    #[serde(default)]
    split: Option<String>,
    label: String,
    #[serde(default)]
    eval_file: Option<PathBuf>,
}

/// The kind of a held-out take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Label {
    /// « Jarvis ».
    Positive,
    /// A close word or a mention.
    Negative,
    /// The room, for false wakes.
    Ambient,
}

/// What the takes give at one threshold.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TakesRow {
    /// The threshold, or the default setting's for the stage.
    pub threshold: f64,
    /// Share of the « Jarvis » takes that wake Jarvis.
    pub recall: f64,
    /// Share of the close words and mentions that wake Jarvis.
    pub close_words_accepted: f64,
    /// Wakes per hour of the room's files.
    pub room_false_wakes_per_hour: f64,
}

/// The report of `chain takes`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TakesReport {
    /// The classifier, and the verifier when there is one.
    pub model: String,
    /// Whether the verifier judged.
    pub verified: bool,
    /// « Jarvis » takes.
    pub positives: usize,
    /// Close words and mentions.
    pub negatives: usize,
    /// Hours of room audio.
    pub room_hours: f64,
    /// At [`THRESHOLDS`].
    pub thresholds: Vec<TakesRow>,
    /// At the default setting (`WakeSensitivity::default`), for this stage.
    pub default_setting: TakesRow,
}

/// Arguments of `jarvis-bench chain takes`.
#[derive(Debug, clap::Args)]
pub struct TakesArgs {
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

/// Runs `jarvis-bench chain takes`.
///
/// # Errors
///
/// When a model, the list or a clip cannot be read, or a report cannot be
/// written.
pub fn run(args: &TakesArgs) -> anyhow::Result<()> {
    let files = Oww::files(&args.wake_models, args.wake_verifier.as_deref());
    let info = Oww::info(&files);
    if let Some(path) = files.verifier.as_ref().filter(|path| !path.is_file()) {
        anyhow::bail!("no verifier at {}", path.display());
    }
    let mut model = OpenWakeWord::open(&files)?;
    let report = measure(&mut model, &args.takes, info.model)?;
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
    std::fs::write(&md, markdown(&report)).with_context(|| format!("report {}", md.display()))?;
    tracing::info!(report = %md.display(), "takes measured");
    Ok(())
}

/// Scores of each held-out take.
#[derive(Debug, Default)]
struct Scores {
    positive: Vec<f32>,
    negative: Vec<f32>,
    ambient: Vec<Vec<f32>>,
}

/// Scores the held-out takes of `takes` (`takes.jsonl`; its clips are named
/// from its folder) with `model`.
///
/// # Errors
///
/// When the list or a clip cannot be read, or the model fails.
pub fn measure(
    model: &mut OpenWakeWord,
    takes: &Path,
    name: String,
) -> anyhow::Result<TakesReport> {
    let folder = takes.parent().unwrap_or(Path::new("."));
    let text =
        std::fs::read_to_string(takes).with_context(|| format!("takes {}", takes.display()))?;
    let mut scores = Scores::default();
    let mut buffer = Vec::new();
    for (line, row) in text
        .lines()
        .enumerate()
        .filter(|(_, row)| !row.trim().is_empty())
    {
        let take: Take = serde_json::from_str(row)
            .with_context(|| format!("{}:{}", takes.display(), line + 1))?;
        let (true, Some("eval"), Some(file)) = (take.kept, take.split.as_deref(), &take.eval_file)
        else {
            continue;
        };
        let label = match take.label.as_str() {
            "positive" => Label::Positive,
            "negative" => Label::Negative,
            "ambient" => Label::Ambient,
            other => anyhow::bail!("{}:{}: unknown label {other}", takes.display(), line + 1),
        };
        let path = folder.join(file);
        let audio = crate::wav::read(&path).with_context(|| format!("take {}", path.display()))?;
        model.reset();
        buffer.clear();
        model.score(&audio, &mut buffer)?;
        let peak = buffer.iter().copied().fold(0.0_f32, f32::max);
        match label {
            Label::Positive => scores.positive.push(peak),
            Label::Negative => scores.negative.push(peak),
            Label::Ambient => scores.ambient.push(buffer.clone()),
        }
    }
    anyhow::ensure!(!scores.positive.is_empty(), "no held-out « Jarvis » take");
    let stage = model.stage();
    let room_hours = scores
        .ambient
        .iter()
        .map(|stream| ratio(stream.len() + WINDOW - 1, 1) * SCORE_SECONDS / 3_600.0)
        .fold(0.0, |sum, hours| sum + hours);
    let at = |wakes: &dyn Fn(f32) -> bool, threshold: f64| TakesRow {
        threshold,
        recall: share(&scores.positive, wakes),
        close_words_accepted: share(&scores.negative, wakes),
        room_false_wakes_per_hour: if room_hours > 0.0 {
            let wakes: usize = scores.ambient.iter().map(|s| room_wakes(s, wakes)).sum();
            ratio(wakes, 1) / room_hours
        } else {
            0.0
        },
    };
    let sensitivity = WakeSensitivity::default();
    let default_threshold = sensitivity.margin(stage).map_or(1.0, |margin| 1.0 - margin);
    Ok(TakesReport {
        model: name,
        verified: stage == WakeStage::Verifier,
        positives: scores.positive.len(),
        negatives: scores.negative.len(),
        room_hours,
        thresholds: THRESHOLDS
            .iter()
            .map(|&t| at(&|score| f64::from(score) >= t, t))
            .collect(),
        default_setting: at(&|score| sensitivity.wakes(stage, score), default_threshold),
    })
}

/// The share of `peaks` that wake Jarvis; 0 for none.
fn share(peaks: &[f32], wakes: &dyn Fn(f32) -> bool) -> f64 {
    if peaks.is_empty() {
        return 0.0;
    }
    ratio(
        peaks.iter().filter(|&&peak| wakes(peak)).count(),
        peaks.len(),
    )
}

/// `n / d` for counts far below 2^52.
#[expect(
    clippy::cast_precision_loss,
    reason = "counts of takes and scores, exact in an f64"
)]
fn ratio(n: usize, d: usize) -> f64 {
    n as f64 / d as f64
}

/// Wakes in a stream of scores, one per [`REFRACTORY`] scores at most.
fn room_wakes(stream: &[f32], wakes: &dyn Fn(f32) -> bool) -> usize {
    let mut last: Option<usize> = None;
    let mut count = 0;
    for (i, &score) in stream.iter().enumerate() {
        if wakes(score) && last.is_none_or(|last| i >= last + REFRACTORY) {
            last = Some(i);
            count += 1;
        }
    }
    count
}

/// The report as a Markdown table.
#[must_use]
pub fn markdown(report: &TakesReport) -> String {
    let mut out = format!(
        "# Wake word on the held-out takes\n\n{}, verifier: {}; {} « Jarvis » takes, {} close \
         words, {:.2} h of room.\n\n| Threshold | Recall | Close words accepted | Room false \
         wakes/h |\n|---|---|---|---|\n",
        report.model,
        if report.verified { "yes" } else { "no" },
        report.positives,
        report.negatives,
        report.room_hours
    );
    let rows = report.thresholds.iter().chain([&report.default_setting]);
    for (i, row) in rows.enumerate() {
        let name = if i == report.thresholds.len() {
            format!("default setting ({:.4})", row.threshold)
        } else {
            format!("{}", row.threshold)
        };
        out.push_str(&format!(
            "| {name} | {:.3} | {:.3} | {:.1} |\n",
            row.recall, row.close_words_accepted, row.room_false_wakes_per_hour
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_wake_silences_the_next_16_scores() {
        let mut stream = vec![0.0; 40];
        stream[0] = 1.0;
        stream[15] = 1.0;
        stream[16] = 1.0;
        stream[39] = 1.0;
        let wakes = |score: f32| score >= 0.5;
        assert_eq!(
            room_wakes(&stream, &wakes),
            3,
            "0, 16 and 39; 15 is silenced"
        );
    }

    #[test]
    fn a_share_of_takes() {
        let wakes = |score: f32| score >= 0.5;
        assert_eq!(share(&[0.2, 0.6, 0.9, 0.4], &wakes), 0.5);
        assert_eq!(share(&[], &wakes), 0.0);
    }
}
