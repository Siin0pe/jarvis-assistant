//! The answers a speech synthesis bench speaks: one JSON object per line,
//! a language and the sentences of the answer, as the core cuts them.
//!
//! ```text
//! {"lang":"fr","sentences":["Oui.","Il fait 12 degrés à Paris ce matin."]}
//! ```

use std::path::{Path, PathBuf};

use jarvis_protocol::Lang;
use serde::Deserialize;

/// One answer of Jarvis, sentence by sentence.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Answer {
    /// The language it is spoken in.
    pub lang: Lang,
    /// Its sentences, in order: what `tts.speak` gets, one at a time.
    pub sentences: Vec<String>,
}

/// Error while reading the answers.
#[derive(Debug, thiserror::Error)]
pub enum AnswersError {
    /// The file cannot be read.
    #[error("cannot read {path}")]
    Read {
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// A line is not an answer.
    #[error("line {line}: not an answer")]
    Json {
        /// The line, counted from 1.
        line: usize,
        /// The cause.
        #[source]
        source: serde_json::Error,
    },
    /// An answer has no sentence, or a blank one: it would measure nothing.
    #[error("line {line}: an answer needs sentences, none of them blank")]
    Blank {
        /// The line, counted from 1.
        line: usize,
    },
    /// The file holds no answer.
    #[error("{path} holds no answer")]
    Empty {
        /// The file.
        path: PathBuf,
    },
}

/// Reads the answers of `path`, in order. Blank lines are skipped.
///
/// # Errors
///
/// An [`AnswersError`] for an unreadable file, a line that is not an
/// answer, an answer without sentences, or a file without answers.
pub fn load(path: &Path) -> Result<Vec<Answer>, AnswersError> {
    let text = std::fs::read_to_string(path).map_err(|source| AnswersError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let mut answers = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        if line.trim().is_empty() {
            continue;
        }
        let answer: Answer = serde_json::from_str(line).map_err(|source| AnswersError::Json {
            line: line_number,
            source,
        })?;
        if answer.sentences.is_empty() || answer.sentences.iter().any(|s| s.trim().is_empty()) {
            return Err(AnswersError::Blank { line: line_number });
        }
        answers.push(answer);
    }
    if answers.is_empty() {
        return Err(AnswersError::Empty {
            path: path.to_path_buf(),
        });
    }
    Ok(answers)
}

#[cfg(test)]
mod tests {
    use super::{Answer, AnswersError, Lang, Path, load};

    fn load_text(text: &str) -> Result<Vec<Answer>, AnswersError> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("answers.jsonl");
        std::fs::write(&path, text).unwrap();
        load(&path)
    }

    #[test]
    fn reads_answers_in_order() {
        let answers = load_text(concat!(
            r#"{"lang":"fr","sentences":["Oui.","Il est midi."]}"#,
            "\n\n",
            r#"{"lang":"en","sentences":["It is noon."]}"#,
            "\n",
        ))
        .unwrap();
        assert_eq!(
            answers,
            [
                Answer {
                    lang: Lang::Fr,
                    sentences: vec!["Oui.".to_owned(), "Il est midi.".to_owned()],
                },
                Answer {
                    lang: Lang::En,
                    sentences: vec!["It is noon.".to_owned()],
                },
            ]
        );
    }

    #[test]
    fn refuses_what_would_measure_nothing_or_the_wrong_thing() {
        assert!(matches!(
            load_text(r#"{"lang":"fr","sentences":[]}"#),
            Err(AnswersError::Blank { line: 1 })
        ));
        assert!(matches!(
            load_text("\n{\"lang\":\"fr\",\"sentences\":[\"Oui.\",\" \"]}"),
            Err(AnswersError::Blank { line: 2 })
        ));
        assert!(matches!(
            load_text(r#"{"lang":"de","sentences":["Ja."]}"#),
            Err(AnswersError::Json { line: 1, .. })
        ));
        assert!(matches!(
            load_text(r#"{"lang":"fr","sentences":["Oui."],"voice":"x"}"#),
            Err(AnswersError::Json { line: 1, .. })
        ));
        assert!(matches!(load_text("\n"), Err(AnswersError::Empty { .. })));
    }

    /// The answers kept in the repository read.
    #[test]
    fn the_repository_answers_read() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/tts/answers.jsonl");
        let answers = load(&path).unwrap();
        for lang in [Lang::Fr, Lang::En] {
            assert!(answers.iter().filter(|a| a.lang == lang).count() >= 8);
        }
    }
}
