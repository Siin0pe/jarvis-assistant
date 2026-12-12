//! The wake word on held-out takes of one speaker (JAR-130): the clips that
//! `scripts/wakeword` `personal` cut and set aside (`takes.jsonl`, split
//! `eval`), scored by Jarvis's [`OpenWakeWord`] as `verifier.evaluate`
//! scores them in Python, so the app's chain, its verifier included, can be
//! checked against the training report's recall, close words and false
//! wakes.
//!
//! Each take streams alone through a reset model, every window scored, as
//! `evaluate` does: a take wakes Jarvis when one score reaches the
//! threshold; a room file counts a wake at a score that reaches it, then
//! none for the next 15 scores, 1.28 s in all (`train.wake_indices`).

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use jarvis_voice::{OpenWakeWord, WakeModel, WakeSensitivity, WakeStage};
use serde::{Deserialize, Serialize};

use super::openwakeword::Oww;

/// The thresholds `train.py` reports (`THRESHOLDS`).
const THRESHOLDS: [f64; 10] = [0.3, 0.5, 0.7, 0.8, 0.9, 0.95, 0.98, 0.99, 0.995, 0.999];

/// Scores from one wake to the next that may count (`REFRACTORY_VECTORS`,
/// 1.28 s): the 15 after a wake count none.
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
    label: Label,
    #[serde(default)]
    eval_file: Option<PathBuf>,
}

/// The kind of a held-out take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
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
    /// At the thresholds `train.py` reports.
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
    let files = Oww::files(&args.wake_models, args.wake_verifier.as_deref())?;
    let mut model = OpenWakeWord::open(&files)?;
    let report = measure(&mut model, &args.takes, Oww::info(&files).model)?;
    let name = if report.verified {
        "takes-verified"
    } else {
        "takes-model"
    };
    let (_, md) = crate::report::write_both(&args.out, name, &report, &markdown(&report))?;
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
fn measure(model: &mut OpenWakeWord, takes: &Path, name: String) -> anyhow::Result<TakesReport> {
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
        if !take.kept || take.split.as_deref() != Some("eval") {
            continue;
        }
        let Some(file) = &take.eval_file else {
            anyhow::bail!(
                "{}:{}: a held-out take without `eval_file`",
                takes.display(),
                line + 1
            );
        };
        let path = folder.join(file);
        let audio = crate::wav::read(&path).with_context(|| format!("take {}", path.display()))?;
        model.reset();
        buffer.clear();
        model.score(&audio, &mut buffer)?;
        let peak = buffer.iter().copied().fold(0.0_f32, f32::max);
        match take.label {
            Label::Positive => scores.positive.push(peak),
            Label::Negative => scores.negative.push(peak),
            Label::Ambient => scores.ambient.push(std::mem::take(&mut buffer)),
        }
    }
    // An empty category would read as a perfect score.
    anyhow::ensure!(!scores.positive.is_empty(), "no held-out « Jarvis » take");
    anyhow::ensure!(!scores.negative.is_empty(), "no held-out close word");
    anyhow::ensure!(!scores.ambient.is_empty(), "no held-out room file");
    let stage = model.stage();
    let room_hours = scores
        .ambient
        .iter()
        .map(|stream| count(stream.len() + WINDOW - 1) * SCORE_SECONDS / 3_600.0)
        .sum::<f64>();
    let at = |wakes: &dyn Fn(f32) -> bool, threshold: f64| TakesRow {
        threshold,
        recall: share(&scores.positive, wakes),
        close_words_accepted: share(&scores.negative, wakes),
        room_false_wakes_per_hour: if room_hours > 0.0 {
            let wakes: usize = scores.ambient.iter().map(|s| room_wakes(s, wakes)).sum();
            count(wakes) / room_hours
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
    count(peaks.iter().filter(|&&peak| wakes(peak)).count()) / count(peaks.len())
}

/// A count of takes or scores, far below 2^52.
#[expect(
    clippy::cast_precision_loss,
    reason = "counts of takes and scores, exact in an f64"
)]
fn count(n: usize) -> f64 {
    n as f64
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
fn markdown(report: &TakesReport) -> String {
    use std::fmt::Write as _;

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
    let default = &report.default_setting;
    let rows = report
        .thresholds
        .iter()
        .map(|row| (row.threshold.to_string(), row))
        .chain([(
            format!("default setting ({:.4})", default.threshold),
            default,
        )]);
    for (name, row) in rows {
        // Writing to a `String` cannot fail.
        if writeln!(
            out,
            "| {name} | {:.3} | {:.3} | {:.1} |",
            row.recall, row.close_words_accepted, row.room_false_wakes_per_hour
        )
        .is_err()
        {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_wake_silences_the_next_15_scores() {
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
