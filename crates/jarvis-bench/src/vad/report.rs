//! The report of a speech detection bench: JSON for tools, Markdown for
//! people.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::engine::Engine;
use super::score::{NoiseCounts, SpeechSummary};
use super::timeline::FRAME_SECONDS;
use crate::load::Load;
use crate::machine::Machine;
use crate::metrics::resources::ResourceStats;
use crate::replay::Pace;
use crate::report::{ReportError, write_new};

/// Everything a speech detection bench measured, and what it ran on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VadReport {
    /// When the measure started, UTC, RFC 3339.
    pub date: String,
    /// Name given to the model (`silero-v5`), for the file name.
    pub name: String,
    /// The detector that read the model.
    pub engine: Engine,
    /// Why it cannot be kept whatever it measures.
    pub excluded: Option<String>,
    /// File name of the model.
    pub model: String,
    /// Version of sherpa-onnx.
    pub sherpa_onnx: String,
    /// The machine.
    pub machine: Machine,
    /// The background load started by the bench.
    pub load: Load,
    /// A load started outside the bench, as described on the command line
    /// (`nice -n 10 stress-ng --cpu 4`).
    pub load_note: Option<String>,
    /// Pace of the frames.
    pub pace: Pace,
    /// Hysteresis, but the threshold, which each run sets.
    pub settings: SettingsReport,
    /// One run per threshold.
    pub runs: Vec<ThresholdRun>,
    /// Time the detector took per frame, over every run.
    pub timing: Timing,
    /// Process and machine resources over every run.
    pub resources: ResourceStats,
}

/// The hysteresis of a report, in its own units.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsReport {
    /// Silence that ends speech, in milliseconds.
    pub min_silence_ms: u64,
    /// Shortest speech, in milliseconds.
    pub min_speech_ms: u64,
    /// Longest speech, in seconds.
    pub max_speech_s: u64,
    /// Threads of ONNX Runtime.
    pub threads: u16,
}

/// Results at one threshold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThresholdRun {
    /// Speech probability threshold.
    pub threshold: f32,
    /// One result per set of recordings.
    pub sets: Vec<SetResult>,
}

/// What a set of recordings is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SetKind {
    /// A corpus of speech with its reference.
    Speech,
    /// One recording with no speech to detect.
    Noise,
    /// A corpus with a noise recording under it.
    Mixed {
        /// Name of the noise recording.
        noise: String,
        /// Speech power over the noise's, in dB.
        snr_db: f64,
    },
}

/// Results of one set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetResult {
    /// Corpus folder or noise file name.
    pub name: String,
    /// What the set is.
    pub kind: SetKind,
    /// Seconds of audio.
    pub audio_seconds: f64,
    /// Starts and ends, for a set with a reference.
    pub speech: Option<SpeechSummary>,
    /// Triggers, for a noise recording.
    pub noise: Option<NoiseCounts>,
}

/// Time the detector took per 32 ms frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timing {
    /// Frames read.
    pub frames: usize,
    /// Detector time over audio time.
    pub real_time_factor: f64,
    /// Mean time of a frame, in milliseconds.
    pub mean_ms: f64,
    /// 99th percentile, in milliseconds.
    pub p99_ms: f64,
    /// Longest frame, in milliseconds.
    pub max_ms: f64,
    /// Frames that took longer than a frame lasts (32 ms): a detector that
    /// falls behind the microphone.
    pub over_budget: usize,
}

impl Timing {
    /// Timing of the frame times `compute`.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "frame counts stay far below 2^52; a rank within the slice"
    )]
    pub fn of(compute: &[Duration]) -> Self {
        let mut ms: Vec<f64> = compute.iter().map(|d| d.as_secs_f64() * 1e3).collect();
        ms.sort_by(f64::total_cmp);
        let Some(&max_ms) = ms.last() else {
            return Self::default();
        };
        let total_ms: f64 = ms.iter().sum();
        let budget_ms = FRAME_SECONDS * 1e3;
        let rank = ((ms.len() - 1) as f64 * 0.99).round() as usize;
        Self {
            frames: ms.len(),
            real_time_factor: total_ms / (ms.len() as f64 * budget_ms),
            mean_ms: total_ms / ms.len() as f64,
            p99_ms: ms[rank],
            max_ms,
            over_budget: ms.iter().filter(|&&t| t > budget_ms).count(),
        }
    }
}

impl VadReport {
    /// File name of the report, without extension: model, load and date.
    #[must_use]
    pub fn stem(&self) -> String {
        let load = match &self.load {
            Load::Idle if self.load_note.is_some() => "external".to_owned(),
            Load::Idle => "idle".to_owned(),
            Load::StressNg { cpu_workers, .. } => format!("cpu{cpu_workers}"),
        };
        let pace = if matches!(self.pace, Pace::Unpaced) {
            ""
        } else {
            "-paced"
        };
        let date: String = self
            .date
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        format!("vad-{}-{load}{pace}-{date}", self.name)
    }

    /// Writes `<stem>.json` and `<stem>.md` in `dir`, never over an existing
    /// file, and returns their paths.
    ///
    /// # Errors
    ///
    /// When `dir` or a file cannot be written, or a file already exists.
    pub fn write(&self, dir: &Path) -> Result<(PathBuf, PathBuf), ReportError> {
        std::fs::create_dir_all(dir).map_err(|source| ReportError::Write {
            path: dir.to_path_buf(),
            source,
        })?;
        let json = dir.join(format!("{}.json", self.stem()));
        let markdown = dir.join(format!("{}.md", self.stem()));
        write_new(&json, &(serde_json::to_string_pretty(self)? + "\n"))?;
        write_new(&markdown, &self.markdown())?;
        Ok((json, markdown))
    }

    /// The report for people.
    #[must_use]
    pub fn markdown(&self) -> String {
        let mut md = self.header();
        for run in &self.runs {
            line(&mut md, &format!("## Threshold {:.2}\n", run.threshold));
            line(&mut md, TABLE_HEAD);
            for set in &run.sets {
                line(&mut md, &row(set));
            }
            md.push('\n');
        }
        md
    }

    /// Title, model, machine, load and timing.
    fn header(&self) -> String {
        let (s, t, r, m) = (&self.settings, &self.timing, &self.resources, &self.machine);
        let load = match (&self.load, &self.load_note) {
            (
                Load::StressNg {
                    cpu_workers,
                    version,
                },
                _,
            ) => format!("`stress-ng --cpu {cpu_workers}` ({version})"),
            (Load::Idle, Some(note)) => format!("started outside the bench: {note}"),
            (Load::Idle, None) => "none started by the bench".to_owned(),
        };
        let pace = match self.pace {
            Pace::Paced { speed } => format!("paced, {speed}× real time"),
            Pace::Unpaced => "unpaced".to_owned(),
        };
        let mut md = format!(
            "# Speech detection bench: {} ({})\n\n",
            self.name, self.date
        );
        if let Some(why) = &self.excluded {
            line(
                &mut md,
                &format!("**{why}.** Measured as a reference only.\n"),
            );
        }
        line(
            &mut md,
            &format!(
                "- Model: `{}`, engine {:?}, sherpa-onnx {}, {} thread(s)\n\
                 - Hysteresis: shortest speech {} ms, silence that ends it {} ms, longest speech {} s; 32 ms frames\n\
                 - Machine: {} ({} logical cores), {}, load average {:.2} at start\n\
                 - Background load: {load}; frames {pace}\n\
                 - Per frame: mean {:.3} ms, p99 {:.3} ms, max {:.3} ms, {} of {} over 32 ms; real-time factor {:.4}\n\
                 - Process CPU: mean {:.1} % of one core, peak {:.1} %; machine {:.1} %; RSS peak {:.0} MiB\n",
                self.model,
                self.engine,
                self.sherpa_onnx,
                s.threads,
                s.min_speech_ms,
                s.min_silence_ms,
                s.max_speech_s,
                m.cpu,
                m.logical_cores,
                m.os,
                m.load_average[0],
                t.mean_ms,
                t.p99_ms,
                t.max_ms,
                t.over_budget,
                t.frames,
                t.real_time_factor,
                r.cpu_mean_percent,
                r.cpu_peak_percent,
                r.machine_cpu_mean_percent,
                r.rss_peak_mib,
            ),
        );
        md
    }
}

/// Head of a threshold's table.
const TABLE_HEAD: &str = "| Set | Audio | Utterances | Missed | Merged | Cuts | False triggers | Start delay median / p90 / max | End delay median / p90 | Audio to keep before |\n\
     |---|---|---|---|---|---|---|---|---|---|";

/// The table row of a set.
fn row(set: &SetResult) -> String {
    let name = match &set.kind {
        SetKind::Mixed { noise, snr_db } => format!("{} + {noise} at {snr_db} dB", set.name),
        _ => set.name.clone(),
    };
    let audio = format!("{:.0} s", set.audio_seconds);
    if let Some(sp) = &set.speech {
        let start = sp.start_delay.map_or_else(
            || "—".to_owned(),
            |d| {
                format!(
                    "{:.0} / {:.0} / {:.0} ms",
                    d.median * 1e3,
                    d.p90 * 1e3,
                    d.max * 1e3
                )
            },
        );
        let end = sp.end_delay.map_or_else(
            || "—".to_owned(),
            |d| format!("{:.0} / {:.0} ms", d.median * 1e3, d.p90 * 1e3),
        );
        format!(
            "| {name} | {audio} | {} | {} | {} | {} | {} | {start} | {end} | {:.0} ms |",
            sp.utterances,
            sp.missed,
            sp.merged,
            sp.cuts,
            sp.false_triggers,
            sp.pre_speech_needed * 1e3,
        )
    } else if let Some(noise) = &set.noise {
        format!(
            "| {name} (no speech to detect) | {audio} | — | — | — | — | {} ({:.1}/min, {:.1} s of speech) | — | — | — |",
            noise.triggers,
            noise.triggers_per_minute(),
            noise.speech_seconds,
        )
    } else {
        format!("| {name} | {audio} | — | — | — | — | — | — | — | — |")
    }
}

/// Adds `text` and a line break.
fn line(md: &mut String, text: &str) {
    md.push_str(text);
    md.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_of_frame_times() {
        // Two slow frames in 100: the 99th percentile (nearest rank, the
        // 99th value) is one of them.
        let mut compute = vec![Duration::from_millis(1); 98];
        compute.extend([Duration::from_millis(40); 2]);
        let timing = Timing::of(&compute);
        assert_eq!(timing.frames, 100);
        assert_eq!(timing.over_budget, 2);
        assert!((timing.max_ms - 40.0).abs() < 1e-9);
        assert!((timing.p99_ms - 40.0).abs() < 1e-9);
        assert!((timing.mean_ms - 1.78).abs() < 1e-9);
        // 178 ms of work for 100 frames of 32 ms.
        assert!((timing.real_time_factor - 178.0 / 3200.0).abs() < 1e-9);
        // One slow frame in 100 is not the 99th percentile.
        let mut one = vec![Duration::from_millis(1); 99];
        one.push(Duration::from_millis(40));
        assert!((Timing::of(&one).p99_ms - 1.0).abs() < 1e-9);
        assert_eq!(Timing::of(&[]), Timing::default());
    }
}
