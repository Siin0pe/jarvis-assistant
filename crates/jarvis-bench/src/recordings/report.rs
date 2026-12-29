//! The report of `jarvis-bench recordings`: counts and rates per
//! recognition model and session, in JSON and Markdown. Nothing of what
//! was said.

use std::path::Path;

use jarvis_protocol::RecognitionModel;
use serde::Serialize;

use super::score::{Share, Tally};
use crate::machine::Machine;
use crate::report::{date_stem, machine_line, write_both};

/// One recognition model over every session.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelRun {
    /// The model of the settings.
    pub recognition: RecognitionModel,
    /// Time to load the recognizer, in seconds.
    pub load_s: f64,
    /// Audio given to the chain, padding and both replays included, in
    /// seconds.
    pub audio_s: f64,
    /// Time inside the chain, in seconds.
    pub busy_s: f64,
    /// Whether Jarvis's voice played alone (`--played`) cut him; `None`
    /// without `--played`.
    pub over_voice_alone_cut: Option<bool>,
    /// Each session's tallies, in the order given.
    pub sessions: Vec<Tally>,
}

impl ModelRun {
    /// Time inside the chain per second of audio.
    #[must_use]
    pub fn real_time_factor(&self) -> f64 {
        if self.audio_s > 0.0 {
            self.busy_s / self.audio_s
        } else {
            0.0
        }
    }

    /// Every session's tallies together.
    #[must_use]
    pub fn total(&self) -> Tally {
        let mut total = Tally::default();
        for session in &self.sessions {
            total.merge(session);
        }
        total
    }
}

/// A line of the measures table: its name, and its cell for a tally.
type Row = (&'static str, fn(&Tally) -> String);

/// The whole report.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingsReport {
    /// The machine of the measure.
    pub machine: Machine,
    /// Recordings in the sessions.
    pub recordings: usize,
    /// One run per recognition model.
    pub runs: Vec<ModelRun>,
}

/// The measures of the report, one row each, a cell per tally.
const ROWS: [Row; 20] = [
    ("Name alone: woken at rest", |t| share(t.name_clips_woken)),
    ("Name alone: a call in a conversation", |t| {
        share(t.name_clips_called)
    }),
    ("Names in a row: woken", |t| share(t.series_names_woken)),
    ("Names in a row: extra wakes", |t| {
        t.series_extra_wakes.to_string()
    }),
    ("Name to wake, median / p90 (s of audio)", |t| {
        delays(&t.wake_delays_s)
    }),
    ("Traps with no call in their words: woken", |t| {
        share(t.traps_woken)
    }),
    ("Traps that read as a call written right", |t| {
        share(t.traps_called_in_words)
    }),
    ("Room: wakes / requests heard, per hour", room),
    ("Traps' sentences: word error rate", |t| {
        format!(
            "{:.1} % ({} words)",
            100.0 * t.trap_words.rate(),
            t.trap_words.reference_words
        )
    }),
    (
        "Traps' transcripts: speech started again before them",
        |t| share(t.trap_starts_again),
    ),
    (
        "Traps, conversation opened at the middle: speech start told",
        |t| share(t.opened_started),
    ),
    (
        "Traps, conversation opened at the middle: transcript",
        |t| share(t.opened_heard),
    ),
    ("Traps over Jarvis's voice: cut him", |t| {
        share(t.over_barged)
    }),
    ("Traps over Jarvis's voice: transcript", |t| {
        share(t.over_heard)
    }),
    (
        "Traps over Jarvis's voice: transcripts past 200 characters",
        |t| share(t.over_flow),
    ),
    (
        "Traps over Jarvis's voice: transcripts with his words kept",
        |t| share(t.over_extra_words),
    ),
    ("Stops: missed", |t| share(t.stops_missed)),
    ("Stops: wrong", |t| share(t.stops_wrong)),
    ("Stops over Jarvis's voice: missed", |t| {
        share(t.over_stops_missed)
    }),
    ("Stops over Jarvis's voice: wrong", |t| {
        share(t.over_stops_wrong)
    }),
];

impl RecordingsReport {
    /// The report for people.
    #[must_use]
    pub fn markdown(&self) -> String {
        let mut md = vec!["# Listening bench on recordings\n".to_owned()];
        md.push(machine_line(&self.machine));
        md.push(format!(
            "- {} recordings in {} sessions, each replayed at rest, then in a conversation, \
             with {} s of silence after it; French settings; Nemotron and \
             the second pass on 2 threads each.\n",
            self.recordings,
            self.runs.first().map_or(0, |run| run.sessions.len()),
            super::PAD.as_secs()
        ));
        let columns: Vec<String> = self
            .runs
            .iter()
            .flat_map(|run| {
                let name = format!("{:?}", run.recognition).to_lowercase();
                let mut names: Vec<String> = (1..=run.sessions.len())
                    .map(|session| format!("{name} s{session}"))
                    .collect();
                names.push(format!("{name} all"));
                names
            })
            .collect();
        let tallies: Vec<Tally> = self
            .runs
            .iter()
            .flat_map(|run| {
                let mut all = run.sessions.clone();
                all.push(run.total());
                all
            })
            .collect();
        md.push(format!("| Measure | {} |", columns.join(" | ")));
        md.push(format!("|---|{}", "---:|".repeat(columns.len())));
        for (name, cell) in ROWS {
            let cells: Vec<String> = tallies.iter().map(cell).collect();
            md.push(format!("| {name} | {} |", cells.join(" | ")));
        }
        md.push(
            "\n| Model | Load (s) | Real-time factor | Audio (min) | Voice alone cut |".to_owned(),
        );
        md.push("|---|---:|---:|---:|---:|".to_owned());
        for run in &self.runs {
            let alone = match run.over_voice_alone_cut {
                Some(true) => "yes",
                Some(false) => "no",
                None => "–",
            };
            md.push(format!(
                "| {:?} | {:.1} | {:.3} | {:.1} | {alone} |",
                run.recognition,
                run.load_s,
                run.real_time_factor(),
                run.audio_s / 60.0
            ));
        }
        md.push(
            "\nA wake is given to the latest name said before it, within 4 s; the delay is in \
             audio time, the chain's own time aside. A trap whose words read as a call even \
             written right is a rule's verdict, not the recognizer's. The word error rate \
             compares each trap's sentence with the requests a conversation heard of it. \
             A trap replayed with the conversation opened at its middle stands for the \
             shortcut pressed while the user speaks. A trap over Jarvis's voice starts \
             1.5 s after it, through a simulated room and the echo canceller, Jarvis cut \
             100 ms after the barge-in; his words kept are more than 2 words beyond the \
             sentence. A stop is missed when a sentence that opens on one gives none in a \
             conversation, wrong when any other recording gives one. Over Jarvis's voice, a \
             stop is missed when a trap opening on one fails to cut him, and wrong when the \
             room replayed over his voice or his voice alone cuts him. \
             Real-time factor: time inside the chain / audio given.\n"
                .to_owned(),
        );
        md.join("\n")
    }

    /// Writes `recordings-<date>.json` and `.md` in `dir`, never over a
    /// file.
    ///
    /// # Errors
    ///
    /// When `dir` or a file cannot be written, or a file already exists.
    pub fn write(&self, dir: &Path) -> anyhow::Result<()> {
        let date = jiff::Timestamp::now().to_string();
        let stem = format!("recordings-{}", date_stem(&date));
        let (json, markdown) = write_both(dir, &stem, self, &self.markdown())?;
        tracing::info!(json = %json.display(), markdown = %markdown.display(), "report written");
        Ok(())
    }
}

/// Writes `report` in `dir`.
///
/// # Errors
///
/// As [`RecordingsReport::write`].
pub fn write(dir: &Path, report: &RecordingsReport) -> anyhow::Result<()> {
    report.write(dir)
}

fn share(share: Share) -> String {
    if share.of == 0 {
        return "–".to_owned();
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "recording counts stay far below 2^52"
    )]
    let rate = 100.0 * share.did as f64 / share.of as f64;
    format!("{}/{} ({rate:.0} %)", share.did, share.of)
}

fn delays(delays: &[f64]) -> String {
    if delays.is_empty() {
        return "–".to_owned();
    }
    let mut sorted = delays.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = |quantile: f64| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "an index of a short list, between 0 and its length"
        )]
        let index = ((sorted.len() - 1) as f64 * quantile).round() as usize;
        sorted[index]
    };
    format!("{:.2} / {:.2}", at(0.5), at(0.9))
}

fn room(tally: &Tally) -> String {
    if tally.ambient_seconds <= 0.0 {
        return "–".to_owned();
    }
    let hours = tally.ambient_seconds / 3_600.0;
    #[expect(
        clippy::cast_precision_loss,
        reason = "event counts stay far below 2^52"
    )]
    let per_hour = |count: usize| count as f64 / hours;
    format!(
        "{:.1} / {:.1} ({:.1} min)",
        per_hour(tally.ambient_wakes),
        per_hour(tally.ambient_requests),
        tally.ambient_seconds / 60.0
    )
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::RecognitionModel;

    use super::{ModelRun, RecordingsReport};
    use crate::machine::Machine;
    use crate::recordings::score::{Share, Tally};

    #[test]
    fn markdown_reports_over_voice_stops_and_voice_alone_cut() {
        let tally = Tally {
            over_stops_missed: Share { of: 4, did: 1 },
            over_stops_wrong: Share { of: 2, did: 0 },
            ..Tally::default()
        };
        let machine = Machine {
            host: "bench".to_owned(),
            cpu: "test".to_owned(),
            logical_cores: 4,
            cpu_features: Vec::new(),
            memory_gib: 16.0,
            os: "freebsd".to_owned(),
            kernel: "1.0".to_owned(),
            load_average: [0.0; 3],
        };
        let report = RecordingsReport {
            machine,
            recordings: 6,
            runs: vec![
                ModelRun {
                    recognition: RecognitionModel::Light,
                    load_s: 1.0,
                    audio_s: 60.0,
                    busy_s: 6.0,
                    over_voice_alone_cut: Some(false),
                    sessions: vec![tally.clone()],
                },
                ModelRun {
                    recognition: RecognitionModel::Medium,
                    load_s: 2.0,
                    audio_s: 60.0,
                    busy_s: 12.0,
                    over_voice_alone_cut: Some(true),
                    sessions: vec![tally.clone()],
                },
                ModelRun {
                    recognition: RecognitionModel::Heavy,
                    load_s: 3.0,
                    audio_s: 60.0,
                    busy_s: 18.0,
                    over_voice_alone_cut: None,
                    sessions: vec![tally],
                },
            ],
        };
        let md = report.markdown();
        assert!(md.contains("| Stops over Jarvis's voice: missed | 1/4 (25 %) |"));
        assert!(md.contains("| Stops over Jarvis's voice: wrong | 0/2 (0 %) |"));
        assert!(md.contains("| Light | 1.0 | 0.100 | 1.0 | no |"));
        assert!(md.contains("| Medium | 2.0 | 0.200 | 1.0 | yes |"));
        assert!(md.contains("| Heavy | 3.0 | 0.300 | 1.0 | – |"));
    }
}
