//! A bench corpus: WAV files and the reference transcript of their speech.
//!
//! A corpus is a folder holding `reference.jsonl`, one utterance per line,
//! and the WAV files the lines name:
//!
//! ```json
//! {"audio": "fr-timer.wav", "start": 0.5, "end": 2.32, "lang": "fr", "text": "Mets un minuteur de trois minutes."}
//! ```
//!
//! `start` and `end` bound the speech in the file, in seconds: `end` is the
//! end of speech that the delays are measured from.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::metrics::normalize::{Lang, normalize};
use crate::wav::{self, WavError};

/// Name of the reference file in a corpus folder.
pub const REFERENCE_FILE: &str = "reference.jsonl";

/// One utterance of the reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Utterance {
    /// File name of the recording, in the corpus folder.
    pub audio: String,
    /// Start of speech in the file, in seconds.
    pub start: f64,
    /// End of speech in the file, in seconds.
    pub end: f64,
    /// Language of the utterance.
    pub lang: Lang,
    /// What is said, as written by a person.
    pub text: String,
}

/// A word of the reference, normalized, with the time it ends.
#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceWord {
    /// The normalized word.
    pub text: String,
    /// End of the word in the file, in seconds. Spread over the utterance
    /// in proportion to the characters of its words: an estimate, but the
    /// last word of an utterance ends exactly at its `end`.
    pub end: f64,
    /// Index of its utterance in the file.
    pub utterance: usize,
}

impl AsRef<str> for ReferenceWord {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

/// A recording of the corpus and the utterances it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    /// File name, as `reference.jsonl` gives it.
    pub name: String,
    /// Language of every utterance of the file.
    pub lang: Lang,
    /// Samples at 16 kHz, mono, in [-1, 1].
    pub samples: Vec<f32>,
    /// Utterances of the file, in the order they start.
    pub utterances: Vec<Utterance>,
}

impl Recording {
    /// Its utterances as `(start, end)` in seconds.
    #[must_use]
    pub fn bounds(&self) -> Vec<(f64, f64)> {
        self.utterances.iter().map(|u| (u.start, u.end)).collect()
    }

    /// Words of the reference, normalized, in the order they are said.
    #[must_use]
    pub fn reference_words(&self) -> Vec<ReferenceWord> {
        reference_words(&self.utterances)
    }
}

/// Error while reading a corpus.
#[derive(Debug, thiserror::Error)]
pub enum CorpusError {
    /// The reference file cannot be read.
    #[error("cannot read {path}")]
    Read {
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// A line of the reference is not a valid utterance.
    #[error("{path}:{line}: invalid utterance")]
    Line {
        /// The reference file.
        path: PathBuf,
        /// The line number, from 1.
        line: usize,
        /// The cause.
        #[source]
        source: serde_json::Error,
    },
    /// An utterance has impossible times or text.
    #[error("{path}:{line}: {reason}")]
    Invalid {
        /// The reference file.
        path: PathBuf,
        /// The line number, from 1.
        line: usize,
        /// What is wrong.
        reason: &'static str,
    },
    /// A recording cannot be read.
    #[error("recording {name}")]
    Wav {
        /// File name of the recording.
        name: String,
        /// The cause.
        #[source]
        source: WavError,
    },
    /// The utterances of a recording do not fit in it.
    #[error("recording {name}: {reason}")]
    Bounds {
        /// File name of the recording.
        name: String,
        /// What is wrong.
        reason: &'static str,
    },
    /// The reference holds no utterance.
    #[error("{0} holds no utterance")]
    Empty(PathBuf),
}

/// Name of the corpus folder `dir`, for a report.
///
/// # Errors
///
/// When `dir` cannot be resolved, or has no name (a root).
pub fn name(dir: &Path) -> std::io::Result<String> {
    let dir = dir.canonicalize()?;
    dir.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "the corpus folder has no name",
            )
        })
}

/// Reads the corpus in `dir`: its reference and every recording it names,
/// in the order of their first line.
///
/// # Errors
///
/// A missing or invalid reference, an utterance with impossible times, a
/// file name that is not a plain name in `dir`, or a recording that is not
/// 16 kHz mono WAV: a corpus is used whole or not at all.
pub fn load(dir: &Path) -> Result<Vec<Recording>, CorpusError> {
    let path = dir.join(REFERENCE_FILE);
    let text = std::fs::read_to_string(&path).map_err(|source| CorpusError::Read {
        path: path.clone(),
        source,
    })?;
    let mut recordings: Vec<Recording> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let line_number = index + 1;
        let utterance: Utterance =
            serde_json::from_str(line).map_err(|source| CorpusError::Line {
                path: path.clone(),
                line: line_number,
                source,
            })?;
        if let Err(reason) = check(&utterance) {
            return Err(CorpusError::Invalid {
                path,
                line: line_number,
                reason,
            });
        }
        match recordings.iter_mut().find(|r| r.name == utterance.audio) {
            Some(recording) if recording.lang != utterance.lang => {
                return Err(CorpusError::Invalid {
                    path,
                    line: line_number,
                    reason: "one recording holds one language",
                });
            }
            Some(recording) => recording.utterances.push(utterance),
            None => recordings.push(Recording {
                name: utterance.audio.clone(),
                lang: utterance.lang,
                samples: Vec::new(),
                utterances: vec![utterance],
            }),
        }
    }
    if recordings.is_empty() {
        return Err(CorpusError::Empty(path));
    }
    for recording in &mut recordings {
        recording.samples =
            wav::read(&dir.join(&recording.name)).map_err(|source| CorpusError::Wav {
                name: recording.name.clone(),
                source,
            })?;
        recording
            .utterances
            .sort_by(|a, b| a.start.total_cmp(&b.start));
        check_bounds(recording)?;
    }
    Ok(recordings)
}

/// Every utterance ends inside its file, and none overlaps the next: the
/// delays are measured from these ends.
fn check_bounds(recording: &Recording) -> Result<(), CorpusError> {
    let length = wav::seconds(recording.samples.len());
    let invalid = |reason| CorpusError::Bounds {
        name: recording.name.clone(),
        reason,
    };
    if recording.utterances.iter().any(|u| u.end > length) {
        return Err(invalid("an utterance ends after the end of the file"));
    }
    if recording
        .utterances
        .windows(2)
        .any(|pair| pair[1].start < pair[0].end)
    {
        return Err(invalid("two utterances overlap"));
    }
    Ok(())
}

fn check(utterance: &Utterance) -> Result<(), &'static str> {
    let name = Path::new(&utterance.audio);
    if name.file_name().is_none_or(|file| file != name.as_os_str()) {
        return Err("audio must be a file name in the corpus folder");
    }
    if !(utterance.start.is_finite() && utterance.end.is_finite()) {
        return Err("start and end must be numbers");
    }
    if utterance.start < 0.0 || utterance.end <= utterance.start {
        return Err("start must be positive and before end");
    }
    if normalize(&utterance.text, utterance.lang).is_empty() {
        return Err("text holds no word");
    }
    Ok(())
}

/// Normalized words of `utterances`, with their estimated ends.
#[must_use]
pub fn reference_words(utterances: &[Utterance]) -> Vec<ReferenceWord> {
    let mut words = Vec::new();
    for (index, utterance) in utterances.iter().enumerate() {
        let tokens = normalize(&utterance.text, utterance.lang);
        let lengths: Vec<usize> = tokens.iter().map(|t| t.chars().count()).collect();
        let ends = word_ends(utterance, &lengths);
        words.extend(
            tokens
                .into_iter()
                .zip(ends)
                .map(|(text, end)| ReferenceWord {
                    text,
                    end,
                    utterance: index,
                }),
        );
    }
    words
}

/// Ends of words of `lengths` characters said over `utterance`, spread in
/// proportion to their lengths; the last one ends exactly at its `end`.
/// The reference and the fake engine both estimate word ends with it.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "character counts stay far below 2^52"
)]
pub(crate) fn word_ends(utterance: &Utterance, lengths: &[usize]) -> Vec<f64> {
    let total: usize = lengths.iter().sum();
    let span = utterance.end - utterance.start;
    let mut said = 0;
    let mut ends: Vec<f64> = lengths
        .iter()
        .map(|length| {
            said += length;
            utterance.start + span * said as f64 / total.max(1) as f64
        })
        .collect();
    if let Some(last) = ends.last_mut() {
        *last = utterance.end;
    }
    ends
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav::SAMPLE_RATE;

    fn utterance(audio: &str, start: f64, end: f64, text: &str) -> Utterance {
        Utterance {
            audio: audio.into(),
            start,
            end,
            lang: Lang::Fr,
            text: text.into(),
        }
    }

    #[test]
    fn word_ends_are_spread_by_characters() {
        let words = reference_words(&[utterance("a.wav", 1.0, 2.0, "Oui, 2 bugs.")]);
        let texts: Vec<_> = words.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(texts, ["oui", "deux", "bugs"]);
        assert!((words[0].end - (1.0 + 3.0 / 11.0)).abs() < 1e-9);
        assert!((words[2].end - 2.0).abs() < f64::EPSILON);
        assert_eq!(words[2].utterance, 0);
    }

    fn write_corpus(lines: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(REFERENCE_FILE), lines).unwrap();
        wav::write(&dir.path().join("a.wav"), &vec![0.0; SAMPLE_RATE as usize]).unwrap();
        dir
    }

    #[test]
    fn loads_recordings_with_their_utterances() {
        let dir = write_corpus(concat!(
            r#"{"audio":"a.wav","start":0.6,"end":0.9,"lang":"fr","text":"Merci."}"#,
            "\n\n",
            r#"{"audio":"a.wav","start":0.1,"end":0.5,"lang":"fr","text":"Salut."}"#,
            "\n",
        ));
        let corpus = load(dir.path()).unwrap();
        assert_eq!(corpus.len(), 1);
        assert_eq!(corpus[0].samples.len(), SAMPLE_RATE as usize);
        let texts: Vec<_> = corpus[0].utterances.iter().map(|u| &u.text).collect();
        assert_eq!(texts, ["Salut.", "Merci."]);
        assert_eq!(corpus[0].lang, Lang::Fr);
    }

    #[test]
    fn refuses_what_it_cannot_measure() {
        for (line, expected) in [
            (
                r#"{"audio":"a.wav","start":1,"end":0.5,"lang":"fr","text":"x"}"#,
                "before end",
            ),
            (
                r#"{"audio":"../a.wav","start":0,"end":1,"lang":"fr","text":"x"}"#,
                "file name",
            ),
            (
                r#"{"audio":"a.wav","start":0,"end":1,"lang":"fr","text":" ?"}"#,
                "no word",
            ),
            (
                r#"{"audio":"a.wav","start":0,"end":1,"lang":"de","text":"x"}"#,
                "invalid utterance",
            ),
            (
                r#"{"audio":"a.wav","start":0,"end":1,"lang":"fr","text":"x","id":1}"#,
                "invalid utterance",
            ),
            (
                r#"{"audio":"b.wav","start":0,"end":1,"lang":"fr","text":"x"}"#,
                "recording b.wav",
            ),
        ] {
            let dir = write_corpus(line);
            let error = load(dir.path()).unwrap_err().to_string();
            assert!(error.contains(expected), "{line}: {error}");
        }
        let dir = write_corpus(concat!(
            r#"{"audio":"a.wav","start":0,"end":1,"lang":"fr","text":"oui"}"#,
            "\n",
            r#"{"audio":"a.wav","start":1,"end":2,"lang":"en","text":"yes"}"#,
        ));
        let error = load(dir.path()).unwrap_err().to_string();
        assert!(
            error.contains(":2: one recording holds one language"),
            "{error}"
        );
        for (lines, expected) in [
            (
                r#"{"audio":"a.wav","start":0.5,"end":1.5,"lang":"fr","text":"x"}"#,
                "ends after the end",
            ),
            (
                concat!(
                    r#"{"audio":"a.wav","start":0.0,"end":0.6,"lang":"fr","text":"x"}"#,
                    "\n",
                    r#"{"audio":"a.wav","start":0.5,"end":0.9,"lang":"fr","text":"y"}"#,
                ),
                "overlap",
            ),
        ] {
            let dir = write_corpus(lines);
            let error = load(dir.path()).unwrap_err().to_string();
            assert!(error.contains(expected), "{lines}: {error}");
        }
        let dir = write_corpus("\n");
        assert!(matches!(load(dir.path()), Err(CorpusError::Empty(_))));
    }
}
