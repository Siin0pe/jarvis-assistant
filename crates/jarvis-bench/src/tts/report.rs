//! The report of a speech synthesis bench: JSON for tools, Markdown for
//! people.

use std::path::{Path, PathBuf};

use jarvis_protocol::Lang;
use serde::{Deserialize, Serialize};

use super::measure::{AnswerResult, SentenceTiming};
use crate::load::Load;
use crate::machine::Machine;
use crate::metrics::latency::DelayStats;
use crate::metrics::resources::ResourceStats;
use crate::replay::EngineInfo;
use crate::report::{ReportError, cell, write_new};

/// A gap between two sentences longer than this is heard as a hesitation,
/// in seconds.
pub const AUDIBLE_GAP: f64 = 0.05;

/// A straight line through points, by least squares: `intercept + slope × x`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// Value at 0.
    pub intercept: f64,
    /// Increase per unit of x.
    pub slope: f64,
}

impl Line {
    /// The line through `points`; `None` with fewer than two distinct x.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        reason = "point counts stay far below 2^52"
    )]
    pub fn fit(points: &[(f64, f64)]) -> Option<Self> {
        if points.len() < 2 {
            return None;
        }
        let n = points.len() as f64;
        let mean_x = points.iter().map(|p| p.0).sum::<f64>() / n;
        let mean_y = points.iter().map(|p| p.1).sum::<f64>() / n;
        let spread: f64 = points.iter().map(|p| (p.0 - mean_x).powi(2)).sum();
        if spread <= f64::EPSILON {
            return None;
        }
        let slope = points
            .iter()
            .map(|p| (p.0 - mean_x) * (p.1 - mean_y))
            .sum::<f64>()
            / spread;
        Some(Self {
            intercept: mean_y - slope * mean_x,
            slope,
        })
    }
}

/// Results of one language.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LangSummary {
    /// The language.
    pub lang: Lang,
    /// Answers spoken.
    pub answers: usize,
    /// From `speak()` to the first sample, in seconds.
    pub first_sound: Option<DelayStats>,
    /// Gaps between sentences, in seconds.
    pub gaps: Option<DelayStats>,
    /// Gaps longer than [`AUDIBLE_GAP`].
    pub audible_gaps: usize,
    /// Time inside the engine over the length of the speech.
    pub real_time_factor: f64,
    /// Synthesis time against characters, in seconds.
    pub synthesis_per_char: Option<Line>,
    /// Speech length against characters, in seconds.
    pub audio_per_char: Option<Line>,
}

impl LangSummary {
    /// Summary of the answers of `lang` in `answers`; `None` when there is
    /// none.
    #[must_use]
    pub fn of(lang: Lang, answers: &[AnswerResult]) -> Option<Self> {
        let answers: Vec<&AnswerResult> = answers.iter().filter(|a| a.lang == lang).collect();
        if answers.is_empty() {
            return None;
        }
        let first_sound: Vec<f64> = answers.iter().map(|a| a.first_sound_seconds).collect();
        let gaps: Vec<f64> = answers
            .iter()
            .flat_map(|a| a.gaps_seconds.iter().copied())
            .collect();
        let syntheses: Vec<&SentenceTiming> =
            answers.iter().flat_map(|a| a.syntheses.iter()).collect();
        let engine_seconds: f64 = syntheses.iter().map(|s| s.synthesis_seconds).sum();
        let audio: f64 = syntheses.iter().map(|s| s.audio_seconds).sum();
        #[allow(
            clippy::cast_precision_loss,
            reason = "sentence lengths stay far below 2^52"
        )]
        let points = |y: fn(&SentenceTiming) -> f64| -> Vec<(f64, f64)> {
            syntheses.iter().map(|s| (s.chars as f64, y(s))).collect()
        };
        Some(Self {
            lang,
            answers: answers.len(),
            first_sound: DelayStats::of(&first_sound),
            gaps: DelayStats::of(&gaps),
            audible_gaps: gaps.iter().filter(|g| **g > AUDIBLE_GAP).count(),
            real_time_factor: ratio(engine_seconds, audio),
            synthesis_per_char: Line::fit(&points(|s| s.synthesis_seconds)),
            audio_per_char: Line::fit(&points(|s| s.audio_seconds)),
        })
    }
}

/// Everything a speech synthesis bench measured, and what it ran on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsReport {
    /// When the measure started, UTC, RFC 3339.
    pub date: String,
    /// The engine under test.
    pub engine: EngineInfo,
    /// The reference voice of each language, by file name.
    pub voices: Vec<(Lang, String)>,
    /// The machine.
    pub machine: Machine,
    /// The background load.
    pub load: Load,
    /// The queue's `min_sentence_chars`.
    pub min_sentence_chars: usize,
    /// Process and machine resources over the whole measure, model loading
    /// included.
    pub resources: ResourceStats,
    /// Time to load the model, in seconds.
    pub load_seconds: f64,
    /// Time of the warm-up sentences, one per language, in seconds.
    pub warm_up_seconds: f64,
    /// Results per language.
    pub langs: Vec<LangSummary>,
    /// Results of each answer.
    pub answers: Vec<AnswerResult>,
}

impl TtsReport {
    /// File name of the report, without extension.
    #[must_use]
    pub fn stem(&self) -> String {
        let load = self.load.label();
        let date: String = self
            .date
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        format!(
            "tts-{}-t{}-min{}-{load}-{date}",
            self.engine.name, self.engine.threads, self.min_sentence_chars
        )
    }

    /// Writes `<stem>.json` and `<stem>.md` in `dir`, never over a file,
    /// and returns their paths.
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
        let (engine, machine, resources) = (&self.engine, &self.machine, &self.resources);
        let load = self.load.describe();
        let [one, five, fifteen] = machine.load_average;
        let voices: Vec<String> = self
            .voices
            .iter()
            .map(|(lang, voice)| format!("{lang:?} {voice}"))
            .collect();
        let mut lines = vec![
            format!("# Speech synthesis bench: {}", engine.name),
            String::new(),
            format!("- Date: {}", self.date),
            format!(
                "- Engine: {}, model {}, {}, {} thread(s); voices: {}",
                engine.name,
                engine.model,
                engine.version,
                engine.threads,
                voices.join(", ")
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
            format!(
                "- Queue: `min_sentence_chars` = {}; model loaded in {:.1} s, warmed up in \
                 {:.1} s; process CPU {:.0} % mean, {:.0} % peak; RAM peak {:.0} MiB",
                self.min_sentence_chars,
                self.load_seconds,
                self.warm_up_seconds,
                resources.cpu_mean_percent,
                resources.cpu_peak_percent,
                resources.rss_peak_mib
            ),
            String::new(),
            "| Language | Answers | First sound median / p90 / max | Real-time factor \
             | Gaps > 50 ms | Gap max | Synthesis: fixed + per char | Speech per char |"
                .to_owned(),
            "| -- | --: | --: | --: | --: | --: | --: | --: |".to_owned(),
        ];
        lines.extend(self.langs.iter().map(lang_row));
        lines.extend([
            String::new(),
            "| Language | First sentence | Syntheses | First sound | Longest gap | RTF |"
                .to_owned(),
            "| -- | -- | --: | --: | --: | --: |".to_owned(),
        ]);
        lines.extend(self.answers.iter().map(answer_row));
        lines.extend([
            String::new(),
            "First sound: from `speak()` of the answer's first sentence to its first sample \
             handed to the output, through the sentence queue, every sentence given at once. \
             Gaps: silence between two sentences, the output playing in real time. Real-time \
             factor: time inside the engine / length of the speech. Synthesis and speech per \
             character: least-squares line over the syntheses. CPU in % of one logical core."
                .to_owned(),
            String::new(),
        ]);
        lines.join("\n")
    }
}

/// One language's row of the summary table.
fn lang_row(s: &LangSummary) -> String {
    format!(
        "| {:?} | {} | {} | {:.2} | {} / {} | {} | {} | {} |",
        s.lang,
        s.answers,
        s.first_sound.map_or_else(dash, |d| format!(
            "{} / {} / {} ms",
            ms(d.median),
            ms(d.p90),
            ms(d.max)
        )),
        s.real_time_factor,
        s.audible_gaps,
        s.gaps.map_or(0, |g| g.count),
        s.gaps.map_or_else(dash, |g| format!("{} ms", ms(g.max))),
        s.synthesis_per_char.map_or_else(dash, |l| format!(
            "{} ms + {:.1} ms",
            ms(l.intercept),
            l.slope * 1000.0
        )),
        s.audio_per_char
            .map_or_else(dash, |l| format!("{:.1} ms", l.slope * 1000.0)),
    )
}

/// One answer's row of the detail table.
fn answer_row(a: &AnswerResult) -> String {
    let engine_seconds: f64 = a.syntheses.iter().map(|s| s.synthesis_seconds).sum();
    let audio: f64 = a.syntheses.iter().map(|s| s.audio_seconds).sum();
    format!(
        "| {:?} | {} | {} | {} ms | {} | {:.2} |",
        a.lang,
        cell(&a.first_sentence),
        a.syntheses.len(),
        ms(a.first_sound_seconds),
        a.gaps_seconds
            .iter()
            .copied()
            .reduce(f64::max)
            .map_or_else(dash, |g| format!("{} ms", ms(g))),
        ratio(engine_seconds, audio),
    )
}

/// `part / whole`, 0 when `whole` is 0.
fn ratio(part: f64, whole: f64) -> f64 {
    if whole > 0.0 { part / whole } else { 0.0 }
}

fn dash() -> String {
    "—".to_owned()
}

/// Seconds as whole milliseconds.
fn ms(seconds: f64) -> String {
    format!("{:.0}", seconds * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timing(chars: usize, synthesis_seconds: f64, audio_seconds: f64) -> SentenceTiming {
        SentenceTiming {
            chars,
            synthesis_seconds,
            audio_seconds,
        }
    }

    #[test]
    fn a_line_through_known_points() {
        let line = Line::fit(&[(10.0, 0.2), (20.0, 0.3), (30.0, 0.4)]).unwrap();
        assert!((line.intercept - 0.1).abs() < 1e-9);
        assert!((line.slope - 0.01).abs() < 1e-9);
        assert_eq!(Line::fit(&[(10.0, 0.2)]), None);
        assert_eq!(Line::fit(&[(10.0, 0.2), (10.0, 0.4)]), None);
    }

    #[test]
    fn summarizes_one_language() {
        let answers = [
            AnswerResult {
                lang: Lang::Fr,
                first_sentence: "Oui.".to_owned(),
                first_sound_seconds: 0.2,
                gaps_seconds: vec![0.0, 0.1],
                syntheses: vec![timing(10, 0.2, 1.0), timing(20, 0.3, 2.0)],
            },
            AnswerResult {
                lang: Lang::Fr,
                first_sentence: "Non.".to_owned(),
                first_sound_seconds: 0.4,
                gaps_seconds: vec![],
                syntheses: vec![timing(30, 0.4, 3.0)],
            },
            AnswerResult {
                lang: Lang::En,
                first_sentence: "Yes.".to_owned(),
                first_sound_seconds: 9.0,
                gaps_seconds: vec![9.0],
                syntheses: vec![timing(5, 9.0, 1.0)],
            },
        ];
        let fr = LangSummary::of(Lang::Fr, &answers).unwrap();
        assert_eq!(fr.answers, 2);
        assert!((fr.first_sound.unwrap().median - 0.3).abs() < 1e-9);
        assert_eq!(fr.gaps.unwrap().count, 2);
        assert_eq!(fr.audible_gaps, 1);
        // 0.9 s of synthesis for 6 s of speech.
        assert!((fr.real_time_factor - 0.15).abs() < 1e-9);
        let synthesis = fr.synthesis_per_char.unwrap();
        assert!((synthesis.intercept - 0.1).abs() < 1e-9);
        assert!((synthesis.slope - 0.01).abs() < 1e-9);
        assert!((fr.audio_per_char.unwrap().slope - 0.1).abs() < 1e-9);
        assert_eq!(LangSummary::of(Lang::Fr, &answers[2..]), None);
    }

    #[test]
    fn milliseconds_and_dashes() {
        assert_eq!(ms(0.4294), "429");
        assert_eq!(dash(), "—");
    }
}
