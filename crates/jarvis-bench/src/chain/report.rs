//! The reports of the chain prototype, in JSON and Markdown.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::listen::{ListenStats, WakeGate};
use super::stop::{StopAt, StopTrial};
use crate::load::Load;
use crate::machine::Machine;
use crate::metrics::latency::DelayStats;
use crate::metrics::resources::ResourceStats;
use crate::replay::EngineInfo;
use crate::report::{ReportError, date_stem, load_line, machine_line, write_both};

/// What a microphone gave the capture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    /// The recording played in a loop.
    pub recording: String,
    /// The microphone's rate, in hertz.
    pub sample_rate: u32,
    /// Its channels.
    pub channels: u16,
}

/// The listening chain at rest (ENF-02).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdleReport {
    /// When the measure started (RFC 3339).
    pub date: String,
    /// What the paced microphone played.
    pub source: SourceInfo,
    /// The speech detector's model and settings.
    pub detector: String,
    /// The wake word.
    pub wake: EngineInfo,
    /// When the wake word listens.
    pub gate: WakeGate,
    /// How often the loop reads the capture, in milliseconds.
    pub read_ms: u64,
    /// The machine.
    pub machine: Machine,
    /// The background load.
    pub load: Load,
    /// CPU and memory of the process while it listened, the models
    /// already loaded.
    pub resources: ResourceStats,
    /// Time in each stage.
    pub stats: ListenStats,
}

impl IdleReport {
    /// File name of the report, without extension.
    #[must_use]
    pub fn stem(&self) -> String {
        let gate = match self.gate {
            WakeGate::Always => "always",
            WakeGate::Speech => "speech",
        };
        format!(
            "idle-{gate}-{}-{}",
            self.load.label(),
            date_stem(&self.date)
        )
    }

    /// Writes `<stem>.json` and `<stem>.md` in `dir`, never over a file.
    ///
    /// # Errors
    ///
    /// When `dir` or a file cannot be written, or a file already exists.
    pub fn write(&self, dir: &Path) -> Result<(PathBuf, PathBuf), ReportError> {
        write_both(dir, &self.stem(), self, &self.markdown())
    }

    /// The report for people.
    #[must_use]
    pub fn markdown(&self) -> String {
        let (stats, resources) = (&self.stats, &self.resources);
        let share = |seconds: f64| {
            if stats.seconds > 0.0 {
                seconds / stats.seconds * 100.0
            } else {
                0.0
            }
        };
        let cores = self.machine.logical_cores.max(1);
        #[expect(clippy::cast_precision_loss, reason = "a core count")]
        let machine_share = resources.cpu_mean_percent / cores as f64;
        let lines = [
            "# Listening chain at rest".to_owned(),
            String::new(),
            format!("- Date: {}", self.date),
            format!(
                "- Microphone: no sound device; `{}` played in a loop at {} Hz, {} channel(s), \
                 one callback every 10 ms, through `AudioCapture` (ring, mono mix, resampling)",
                self.source.recording, self.source.sample_rate, self.source.channels
            ),
            format!("- Speech detector: {}", self.detector),
            format!(
                "- Wake word: {}, model {}, {}, {} thread(s), listening {}",
                self.wake.name,
                self.wake.model,
                self.wake.version,
                self.wake.threads,
                match self.gate {
                    WakeGate::Always => "to every sample",
                    WakeGate::Speech => "only during speech",
                }
            ),
            format!("- Capture read every {} ms", self.read_ms),
            machine_line(&self.machine),
            load_line(&self.load, &self.machine, resources),
            String::new(),
            "| Measure | Value |".to_owned(),
            "|---|--:|".to_owned(),
            format!("| Length | {:.0} s |", stats.seconds),
            format!(
                "| Process CPU, mean / peak (% of one core) | {:.2} % / {:.1} % |",
                resources.cpu_mean_percent, resources.cpu_peak_percent
            ),
            format!(
                "| Process CPU, mean (% of the machine's {cores} cores) | {machine_share:.2} % |"
            ),
            format!(
                "| Capture (ring and resampling) | {:.2} % of one core |",
                share(stats.capture_seconds)
            ),
            format!(
                "| Speech detector | {:.2} % of one core |",
                share(stats.detector_seconds)
            ),
            format!(
                "| Wake word | {:.2} % of one core |",
                share(stats.wake_seconds)
            ),
            format!("| RAM peak | {:.0} MiB |", resources.rss_peak_mib),
            format!(
                "| Audio read / dropped | {:.0} s / {} frames |",
                stats.audio_seconds(),
                stats.dropped
            ),
            format!(
                "| Speech starts / wake words | {} / {} |",
                stats.speech_starts, stats.wake_words
            ),
            String::new(),
            "Process CPU from `sysinfo`, every second, the whole bench process (the microphone \
             thread and the sampler included). A stage's share is its time inside its calls \
             over the run's length: wall time, so a stage preempted by the load counts the time \
             it waited."
                .to_owned(),
            String::new(),
        ];
        lines.join("\n")
    }
}

/// The voice stop (§6.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StopReport {
    /// When the measure started (RFC 3339).
    pub date: String,
    /// The voice.
    pub engine: EngineInfo,
    /// The device's rate, in hertz.
    pub sample_rate: u32,
    /// The buffer between the output and the device, in milliseconds.
    pub device_buffer_ms: u64,
    /// Earliest and latest stop after an answer's first sound, in seconds.
    pub stop_window_seconds: (f64, f64),
    /// The machine.
    pub machine: Machine,
    /// The background load.
    pub load: Load,
    /// CPU and memory of the process while it spoke, the voice already
    /// loaded and warmed up.
    pub resources: ResourceStats,
    /// Device periods lost because its thread woke too late.
    pub underruns: u64,
    /// Every stop.
    pub trials: Vec<StopTrial>,
}

impl StopReport {
    /// Delays to silence of the stops that cut sound, in milliseconds: a
    /// stop while the device starved cut none, and is left out.
    #[must_use]
    pub fn silence(&self) -> Option<DelayStats> {
        let sounding: Vec<f64> = self
            .trials
            .iter()
            .filter(|t| t.at == StopAt::Sound)
            .map(|t| t.silence_ms)
            .collect();
        DelayStats::of(&sounding)
    }

    /// File name of the report, without extension.
    #[must_use]
    pub fn stem(&self) -> String {
        format!(
            "stop-{}-buf{}-{}-{}",
            self.engine.name,
            self.device_buffer_ms,
            self.load.label(),
            date_stem(&self.date)
        )
    }

    /// Writes `<stem>.json` and `<stem>.md` in `dir`, never over a file.
    ///
    /// # Errors
    ///
    /// When `dir` or a file cannot be written, or a file already exists.
    pub fn write(&self, dir: &Path) -> Result<(PathBuf, PathBuf), ReportError> {
        write_both(dir, &self.stem(), self, &self.markdown())
    }

    /// The report for people.
    #[must_use]
    pub fn markdown(&self) -> String {
        let count = |at: StopAt| self.trials.iter().filter(|t| t.at == at).count();
        let sounding = self.trials.iter().filter(|t| t.at.in_sentence()).count();
        let starved = count(StopAt::Starved);
        let over = self
            .trials
            .iter()
            .filter(|t| t.at == StopAt::Sound && t.silence_ms >= 100.0)
            .count();
        let ended: Vec<f64> = self.trials.iter().map(|t| t.ended_ms).collect();
        let stats = |s: Option<DelayStats>| {
            s.map_or_else(
                || "—".to_owned(),
                |s| format!("{:.1} / {:.1} / {:.1} ms", s.median, s.p90, s.max),
            )
        };
        let lines = [
            "# Voice stop".to_owned(),
            String::new(),
            format!("- Date: {}", self.date),
            format!(
                "- Voice: {}, model {}, {}, {} thread(s), through `Speaker`",
                self.engine.name, self.engine.model, self.engine.version, self.engine.threads
            ),
            format!(
                "- Output: no sound device; a paced device at {} Hz renders one 10 ms period \
                 every 10 ms from a {} ms buffer, which is not flushed on a stop",
                self.sample_rate, self.device_buffer_ms
            ),
            machine_line(&self.machine),
            load_line(&self.load, &self.machine, &self.resources),
            String::new(),
            "| Measure | Value |".to_owned(),
            "|---|--:|".to_owned(),
            format!(
                "| Stops / while sounding | {} / {sounding} |",
                self.trials.len()
            ),
            format!("| Stops while the device starved inside a sentence (no delay) | {starved} |"),
            format!(
                "| `stop()` → last sample heard, median / p90 / max | {} |",
                stats(self.silence())
            ),
            format!("| Stops at 100 ms or more (the figure of §6.1) | {over} |"),
            format!(
                "| Device periods lost (late render thread) | {} |",
                self.underruns
            ),
            format!(
                "| `stop()` → `tts.ended`, median / p90 / max | {} |",
                stats(DelayStats::of(&ended))
            ),
            String::new(),
            format!(
                "A stop is called between {:.1} and {:.1} s after the answer's first sound. The \
                 delay runs from the call to `Speaker::stop` to the end of the last non-zero \
                 sample the device rendered; a stop that falls in a gap between sentences cut \
                 nothing and is left out of it.",
                self.stop_window_seconds.0, self.stop_window_seconds.1
            ),
            String::new(),
        ];
        lines.join("\n")
    }
}
