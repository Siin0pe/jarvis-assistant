//! Word error rate (WER), by a Levenshtein alignment of words.

use std::ops::AddAssign;

use serde::{Deserialize, Serialize};

/// Error counts between a reference and a hypothesis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WerCounts {
    /// Words of the reference.
    pub reference_words: usize,
    /// Words of the hypothesis.
    pub hypothesis_words: usize,
    /// Reference words recognised as another word.
    pub substitutions: usize,
    /// Reference words missing from the hypothesis.
    pub deletions: usize,
    /// Hypothesis words that are not in the reference.
    pub insertions: usize,
}

impl WerCounts {
    /// Substitutions, deletions and insertions.
    #[must_use]
    pub fn errors(&self) -> usize {
        self.substitutions + self.deletions + self.insertions
    }

    /// Errors per reference word: 0 for a perfect transcript, above 1 when
    /// insertions outnumber the reference. An empty reference gives 0 with
    /// an empty hypothesis, 1 otherwise.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "word counts stay far below 2^52"
    )]
    pub fn rate(&self) -> f64 {
        if self.reference_words == 0 {
            return if self.hypothesis_words == 0 { 0.0 } else { 1.0 };
        }
        self.errors() as f64 / self.reference_words as f64
    }
}

impl AddAssign for WerCounts {
    fn add_assign(&mut self, other: Self) {
        self.reference_words += other.reference_words;
        self.hypothesis_words += other.hypothesis_words;
        self.substitutions += other.substitutions;
        self.deletions += other.deletions;
        self.insertions += other.insertions;
    }
}

/// One step of an alignment, with indexes in the reference and the
/// hypothesis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// The same word on both sides.
    Match {
        /// Index in the reference.
        reference: usize,
        /// Index in the hypothesis.
        hypothesis: usize,
    },
    /// A different word on each side.
    Substitution {
        /// Index in the reference.
        reference: usize,
        /// Index in the hypothesis.
        hypothesis: usize,
    },
    /// A reference word with no hypothesis word.
    Deletion {
        /// Index in the reference.
        reference: usize,
    },
    /// A hypothesis word with no reference word.
    Insertion {
        /// Index in the hypothesis.
        hypothesis: usize,
    },
}

/// The alignment of least cost between two sequences of words.
#[must_use]
pub fn align<R: AsRef<str>, H: AsRef<str>>(reference: &[R], hypothesis: &[H]) -> Vec<Step> {
    let (n, m) = (reference.len(), hypothesis.len());
    let width = m + 1;
    let same = |i: usize, j: usize| reference[i].as_ref() == hypothesis[j].as_ref();
    let mut cost = vec![0_usize; (n + 1) * width];
    for (j, cell) in cost.iter_mut().take(width).enumerate() {
        *cell = j;
    }
    for i in 1..=n {
        cost[i * width] = i;
        for j in 1..=m {
            let diagonal = cost[(i - 1) * width + j - 1] + usize::from(!same(i - 1, j - 1));
            let up = cost[(i - 1) * width + j] + 1;
            let left = cost[i * width + j - 1] + 1;
            cost[i * width + j] = diagonal.min(up).min(left);
        }
    }

    let mut steps = Vec::with_capacity(n.max(m));
    let (mut i, mut j) = (n, m);
    while i > 0 || j > 0 {
        let here = cost[i * width + j];
        if i > 0 && j > 0 {
            let equal = same(i - 1, j - 1);
            if here == cost[(i - 1) * width + j - 1] + usize::from(!equal) {
                i -= 1;
                j -= 1;
                steps.push(if equal {
                    Step::Match {
                        reference: i,
                        hypothesis: j,
                    }
                } else {
                    Step::Substitution {
                        reference: i,
                        hypothesis: j,
                    }
                });
                continue;
            }
        }
        if i > 0 && here == cost[(i - 1) * width + j] + 1 {
            i -= 1;
            steps.push(Step::Deletion { reference: i });
        } else {
            j -= 1;
            steps.push(Step::Insertion { hypothesis: j });
        }
    }
    steps.reverse();
    steps
}

/// Counts the errors between two sequences of normalised words.
#[must_use]
pub fn word_errors<R: AsRef<str>, H: AsRef<str>>(reference: &[R], hypothesis: &[H]) -> WerCounts {
    let mut counts = WerCounts {
        reference_words: reference.len(),
        hypothesis_words: hypothesis.len(),
        ..WerCounts::default()
    };
    for step in align(reference, hypothesis) {
        match step {
            Step::Match { .. } => {}
            Step::Substitution { .. } => counts.substitutions += 1,
            Step::Deletion { .. } => counts.deletions += 1,
            Step::Insertion { .. } => counts.insertions += 1,
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::{Step, align, word_errors};
    use crate::metrics::normalize::{Lang, normalize};

    fn words(text: &str) -> Vec<&str> {
        text.split_whitespace().collect()
    }

    #[test]
    fn identical_is_zero() {
        let counts = word_errors(&words("a b c"), &words("a b c"));
        assert_eq!(counts.errors(), 0);
        assert!(counts.rate().abs() < f64::EPSILON);
    }

    #[test]
    fn one_error_of_each_kind() {
        let counts = word_errors(
            &words("le chat dort sur le tapis"),
            &words("le chien dort le tapis rouge"),
        );
        assert_eq!(
            (counts.substitutions, counts.deletions, counts.insertions),
            (1, 1, 1)
        );
        assert!((counts.rate() - 0.5).abs() < 1e-12);
    }

    #[test]
    fn empty_sides() {
        assert!(word_errors::<&str, &str>(&[], &[]).rate().abs() < f64::EPSILON);
        assert!((word_errors(&[] as &[&str], &words("bruit")).rate() - 1.0).abs() < 1e-12);
        let deleted = word_errors(&words("a b c d"), &[] as &[&str]);
        assert_eq!(deleted.deletions, 4);
        assert!((deleted.rate() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn insertions_can_exceed_the_reference() {
        let counts = word_errors(&words("oui"), &words("euh oui oui alors"));
        assert_eq!(counts.insertions, 3);
        assert!((counts.rate() - 3.0).abs() < 1e-12);
    }

    #[test]
    fn formatting_is_not_an_error() {
        let reference = normalize("Jarvis, mets 3 minutes.", Lang::Fr);
        let hypothesis = normalize("jarvis mets trois minutes", Lang::Fr);
        assert_eq!(word_errors(&reference, &hypothesis).errors(), 0);
    }

    #[test]
    fn alignment_pairs_the_words() {
        assert_eq!(
            align(&words("a b c"), &words("a x c")),
            [
                Step::Match {
                    reference: 0,
                    hypothesis: 0
                },
                Step::Substitution {
                    reference: 1,
                    hypothesis: 1
                },
                Step::Match {
                    reference: 2,
                    hypothesis: 2
                },
            ]
        );
    }

    #[test]
    fn counts_add_up() {
        let mut total = word_errors(&words("a b"), &words("a"));
        total += word_errors(&words("c d"), &words("c d e"));
        assert_eq!(total.reference_words, 4);
        assert_eq!(total.errors(), 2);
        assert!((total.rate() - 0.5).abs() < 1e-12);
    }
}
