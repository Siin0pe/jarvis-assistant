//! The report of a bench: JSON for tools, Markdown for people.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::load::Load;
use crate::machine::Machine;
use crate::metrics::latency::DelayStats;
use crate::metrics::resources::ResourceStats;
use crate::metrics::{RecordingResult, Summary};
use crate::replay::{EngineInfo, Pace};

/// Everything a bench measured, and what it ran on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// When the measure started, UTC, RFC 3339.
    pub date: String,
    /// Name of the corpus folder.
    pub corpus: String,
    /// The engine under test.
    pub engine: EngineInfo,
    /// The machine.
    pub machine: Machine,
    /// The background load.
    pub load: Load,
    /// Pace of the replay.
    pub pace: Pace,
    /// Length of a frame given to the engine, in milliseconds.
    pub frame_ms: u64,
    /// Process and machine resources over the whole measure.
    pub resources: ResourceStats,
    /// Results over the corpus.
    pub summary: Summary,
    /// Results of each recording.
    pub recordings: Vec<RecordingResult>,
}

/// Error while writing a report.
#[derive(Debug, thiserror::Error)]
pub enum ReportError {
    /// A file cannot be written.
    #[error("cannot write {path}")]
    Write {
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// The report cannot be serialized.
    #[error("report json")]
    Json(#[from] serde_json::Error),
}

impl Report {
    /// File name of the report, without extension: engine, load and date,
    /// so the reports of a series have their own files.
    #[must_use]
    pub fn stem(&self) -> String {
        let load = match &self.load {
            Load::Idle => "idle".to_owned(),
            Load::StressNg { cpu_workers, .. } => format!("cpu{cpu_workers}"),
        };
        let date: String = self
            .date
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        format!("{}-{}-{}-{date}", self.corpus, self.engine.name, load)
    }

    /// Writes `<stem>.json` and `<stem>.md` in `dir`, and returns their
    /// paths. Never replaces a file: two reports of the same stem (two
    /// runs in the same second) give an error for the second.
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
        let (engine, machine, summary, resources) =
            (&self.engine, &self.machine, &self.summary, &self.resources);
        let load = match &self.load {
            Load::Idle => "none started by the bench".to_owned(),
            Load::StressNg {
                cpu_workers,
                version,
            } => format!("`stress-ng --cpu {cpu_workers}` ({version})"),
        };
        let [one, five, fifteen] = machine.load_average;
        let pace = match self.pace {
            Pace::Paced { speed } => format!("{speed}× real time"),
            Pace::Unpaced => "unpaced (no delays)".to_owned(),
        };
        let mut lines = vec![
            format!("# Speech recognition bench: {}", engine.name),
            String::new(),
            format!("- Date: {}", self.date),
            format!(
                "- Corpus: {} ({} recordings, {:.1} s of audio)",
                self.corpus, summary.recordings, summary.audio_seconds
            ),
            format!(
                "- Engine: {}, model {}, version {}, {} thread(s)",
                engine.name, engine.model, engine.version, engine.threads
            ),
            format!(
                "- Machine: {}, {} logical cores ({}), {:.1} GiB, {}, kernel {}",
                machine.cpu,
                machine.logical_cores,
                machine.cpu_features.join(", "),
                machine.memory_gib,
                machine.os,
                machine.kernel
            ),
            format!(
                "- Background load: {load}; machine CPU {:.0} % on average during the measure; \
                 load average {one:.2} / {five:.2} / {fifteen:.2} at start",
                resources.machine_cpu_mean_percent
            ),
            format!("- Replay: {pace}, frames of {} ms", self.frame_ms),
            String::new(),
            "| WER | Partial delay median / p90 | Final delay median / p90 | Real-time factor \
             | CPU mean / peak | RAM peak |"
                .to_owned(),
            "| --: | --: | --: | --: | --: | --: |".to_owned(),
            format!(
                "| {} ({} errors / {} words) | {} | {} | {:.2} | {:.0} % / {:.0} % | {:.0} MiB |",
                percent(summary.wer_rate),
                summary.wer.errors(),
                summary.wer.reference_words,
                delay(summary.partial_delay),
                delay(summary.final_delay),
                summary.real_time_factor,
                resources.cpu_mean_percent,
                resources.cpu_peak_percent,
                resources.rss_peak_mib,
            ),
            String::new(),
            "| Recording | Audio | WER | Final delay median / p90 | Transcript |".to_owned(),
            "| -- | --: | --: | --: | -- |".to_owned(),
        ];
        lines.extend(self.recordings.iter().map(|recording| {
            format!(
                "| {} | {:.1} s | {} | {} | {} |",
                cell(&recording.name),
                recording.audio_seconds,
                percent(recording.wer.rate()),
                delay(DelayStats::of(&recording.delays.final_text)),
                cell(&recording.transcript),
            )
        }));
        lines.extend([
            String::new(),
            "WER after normalization (case, punctuation, numbers in words). Delays in seconds \
             of audio: the partial delay runs from the end of a word to the first hypothesis \
             holding it, the final delay from the end of speech to the final text. Real-time \
             factor: time inside the engine / audio length. CPU in % of one logical core."
                .to_owned(),
            String::new(),
        ]);
        lines.join("\n")
    }
}

/// Writes a file that must not exist yet, whole or not at all: a
/// temporary file in the same folder, synced, then moved to `path` unless
/// something is there.
fn write_new(path: &Path, text: &str) -> Result<(), ReportError> {
    let failed = |source| ReportError::Write {
        path: path.to_path_buf(),
        source,
    };
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(failed)?;
    file.write_all(text.as_bytes()).map_err(failed)?;
    file.as_file().sync_all().map_err(failed)?;
    file.persist_noclobber(path).map_err(|e| failed(e.error))?;
    Ok(())
}

fn percent(ratio: f64) -> String {
    format!("{:.1} %", ratio * 100.0)
}

fn delay(stats: Option<DelayStats>) -> String {
    stats.map_or_else(
        || "—".to_owned(),
        |s| format!("{:.2} / {:.2} s", s.median, s.p90),
    )
}

/// Text safe in a Markdown table cell.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_escape_the_table() {
        assert_eq!(cell("a | b\nc"), "a \\| b c");
    }

    #[test]
    fn delays_and_rates() {
        assert_eq!(percent(1.0 / 8.0), "12.5 %");
        assert_eq!(delay(None), "—");
        assert_eq!(delay(DelayStats::of(&[0.25, 0.75])), "0.50 / 0.70 s");
    }
}
