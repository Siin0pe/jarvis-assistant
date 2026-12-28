//! Language of the final texts: the engine's, when it says one.

use std::ops::AddAssign;

use serde::{Deserialize, Serialize};

use super::normalize::Lang;
use crate::replay::Hypothesis;

/// How well the language of the final texts was found.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageCounts {
    /// Final texts with words.
    pub finals: usize,
    /// Those whose language the engine gave.
    pub by_engine: usize,
    /// Those whose language the engine gave and is the recording's.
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
            counts.correct += usize::from(hypothesis.lang == Some(lang));
        }
        counts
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
    use super::{Hypothesis, Lang, LanguageCounts};

    fn final_text(text: &str, lang: Option<Lang>) -> Hypothesis {
        Hypothesis {
            text: text.into(),
            is_final: true,
            lang,
        }
    }

    #[test]
    fn only_the_engine_language_counts_and_empty_texts_do_not_count() {
        let finals = [
            // The engine says English: wrong for a French recording, though
            // the text is French.
            final_text("Éteins la lumière.", Some(Lang::En)),
            // The engine says French: right for a French recording.
            final_text("Rappelle-moi demain.", Some(Lang::Fr)),
            final_text("Allume la lampe.", None),
            final_text("Jarvis.", None),
            final_text("  ", Some(Lang::Fr)),
        ];
        let counts = LanguageCounts::of(Lang::Fr, &finals);
        assert_eq!(
            counts,
            LanguageCounts {
                finals: 4,
                by_engine: 2,
                correct: 1
            }
        );
    }
}
