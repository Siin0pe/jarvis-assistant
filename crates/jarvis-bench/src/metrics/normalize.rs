//! Text normalization before the word error rate: case, punctuation, and
//! numbers spelled out in French or English, by
//! [`jarvis_voice::normalize_words`], which the echo filter shares.

use serde::{Deserialize, Serialize};

/// Language of a text, which decides how its numbers are spelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    /// French.
    Fr,
    /// English.
    En,
}

impl Lang {
    /// The language's code: `fr` or `en`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Fr => "fr",
            Self::En => "en",
        }
    }
}

impl From<jarvis_protocol::Lang> for Lang {
    fn from(lang: jarvis_protocol::Lang) -> Self {
        match lang {
            jarvis_protocol::Lang::Fr => Self::Fr,
            jarvis_protocol::Lang::En => Self::En,
        }
    }
}

impl From<Lang> for jarvis_protocol::Lang {
    fn from(lang: Lang) -> Self {
        match lang {
            Lang::Fr => Self::Fr,
            Lang::En => Self::En,
        }
    }
}

/// Normalizes `text` into words: lower case, no punctuation, apostrophes and
/// hyphens as separators, numbers spelled out in `lang`.
///
/// « Jarvis, mets 3 minutes. » and « jarvis mets trois minutes » give the
/// same words, so formatting is never counted as a recognition error.
#[must_use]
pub fn normalize(text: &str, lang: Lang) -> Vec<String> {
    jarvis_voice::normalize_words(text, lang.into())
}
