//! Language of the final texts: the engine's, when it says one, or found in
//! the text by its function words.

use std::ops::AddAssign;

use serde::{Deserialize, Serialize};

use super::normalize::Lang;
use crate::replay::Hypothesis;

/// French words that are rare in English: articles, pronouns, prepositions.
/// Words of both languages (« a », « on », « me ») are in neither list.
const FRENCH: &[&str] = &[
    "le", "la", "les", "un", "une", "des", "du", "de", "et", "est", "je", "tu", "il", "elle",
    "nous", "vous", "ils", "que", "qui", "pas", "ne", "ce", "ça", "c", "d", "l", "j", "qu", "à",
    "au", "aux", "en", "dans", "pour", "sur", "avec", "mais", "oui", "non", "très", "mets",
    "quelle", "quel", "moi", "mon", "ma", "mes", "y", "plaît", "demain",
];

/// English words that are rare in French.
const ENGLISH: &[&str] = &[
    "the", "an", "and", "is", "are", "i", "you", "he", "she", "it", "we", "they", "that", "what",
    "of", "to", "in", "for", "with", "not", "do", "does", "this", "yes", "no", "my", "your", "be",
    "was", "will", "can", "how", "please", "set", "like", "tomorrow",
];

/// The language whose function words `text` holds more of; `None` on a tie.
#[must_use]
pub fn detect(text: &str) -> Option<Lang> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    let count = |list: &[&str]| words.iter().filter(|w| list.contains(w)).count();
    let (fr, en) = (count(FRENCH), count(ENGLISH));
    match fr.cmp(&en) {
        std::cmp::Ordering::Greater => Some(Lang::Fr),
        std::cmp::Ordering::Less => Some(Lang::En),
        std::cmp::Ordering::Equal => None,
    }
}

/// How well the language of the final texts was found.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageCounts {
    /// Final texts with words.
    pub finals: usize,
    /// Those whose language the engine gave.
    pub by_engine: usize,
    /// Those whose language, the engine's or else the text's, is the
    /// recording's.
    pub correct: usize,
}

impl LanguageCounts {
    /// Counts the final texts of a recording in `lang`.
    #[must_use]
    pub fn of<'a>(lang: Lang, finals: impl IntoIterator<Item = &'a Hypothesis>) -> Self {
        let mut counts = Self::default();
        for hypothesis in finals {
            if hypothesis.text.trim().is_empty() {
                continue;
            }
            counts.finals += 1;
            counts.by_engine += usize::from(hypothesis.lang.is_some());
            let found = hypothesis.lang.or_else(|| detect(&hypothesis.text));
            counts.correct += usize::from(found == Some(lang));
        }
        counts
    }

    /// Correct / finals; 0 when there is none.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "counts of texts stay far below 2^52"
    )]
    pub fn accuracy(&self) -> f64 {
        if self.finals == 0 {
            0.0
        } else {
            self.correct as f64 / self.finals as f64
        }
    }
}

impl AddAssign for LanguageCounts {
    fn add_assign(&mut self, other: Self) {
        self.finals += other.finals;
        self.by_engine += other.by_engine;
        self.correct += other.correct;
    }
}

#[cfg(test)]
mod tests {
    use super::{Hypothesis, Lang, LanguageCounts, detect};

    fn final_text(text: &str, lang: Option<Lang>) -> Hypothesis {
        Hypothesis {
            text: text.into(),
            is_final: true,
            lang,
        }
    }

    #[test]
    fn detects_french_and_english_by_their_function_words() {
        assert_eq!(
            detect("Jarvis, mets un minuteur de 3 minutes."),
            Some(Lang::Fr)
        );
        assert_eq!(detect("Quelle heure est-il à Montréal ?"), Some(Lang::Fr));
        assert_eq!(
            detect("Jarvis, what is the weather like tomorrow?"),
            Some(Lang::En)
        );
        assert_eq!(detect("Jarvis."), None);
    }

    #[test]
    fn the_engine_language_comes_first_and_empty_texts_do_not_count() {
        let finals = [
            // The engine says English: wrong for a French recording, though
            // the text is French.
            final_text("Éteins la lumière.", Some(Lang::En)),
            final_text("Rappelle-moi demain.", None),
            final_text("Jarvis.", None),
            final_text("  ", Some(Lang::Fr)),
        ];
        let counts = LanguageCounts::of(Lang::Fr, &finals);
        assert_eq!(
            counts,
            LanguageCounts {
                finals: 3,
                by_engine: 1,
                correct: 1
            }
        );
        assert!((counts.accuracy() - 1.0 / 3.0).abs() < 1e-12);
        assert!(LanguageCounts::default().accuracy().abs() < f64::EPSILON);
    }
}
