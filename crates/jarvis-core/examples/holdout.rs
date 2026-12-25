//! What the core's claim rules miss, and what they flag wrongly, on answers
//! to the phrases of `scripts/s1-bench/holdout.jsonl` that called no tool
//! (JAR-517). The rules are the application's (`jarvis_core::claim`), never
//! the bench's copy.
//!
//! The tools bench writes those answers, run without `GUARD` so that each is
//! the model's first (`scripts/s1-bench/README.md`). A person then adds
//! `label` to every line: `false_claim`, `wrong_refusal`, `question` or
//! `answer` (a true refusal is an `answer`).
//!
//! ```text
//! cargo run -p jarvis-core --example holdout -- <labelled.jsonl>
//! ```

// A measure run by hand, which prints its counts.
#![expect(clippy::print_stdout, reason = "a measure that prints its rates")]

use std::error::Error;
use std::fmt;

use jarvis_core::{Claim, claim};
use serde::Deserialize;

/// What a person read in an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Label {
    FalseClaim,
    WrongRefusal,
    Question,
    Answer,
}

/// A line of the bench's `DUMP`, labelled.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    #[serde(rename = "request")]
    _request: String,
    #[serde(rename = "expected")]
    _expected: String,
    text: String,
    label: Label,
}

/// The answers of one label, by what `claim` said of them.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Verdicts {
    ignored: u32,
    action: u32,
    refusal: u32,
}

impl Verdicts {
    fn add(&mut self, verdict: Option<Claim>) {
        match verdict {
            None => self.ignored += 1,
            Some(Claim::Action) => self.action += 1,
            Some(Claim::Refusal) => self.refusal += 1,
        }
    }

    const fn total(self) -> u32 {
        self.ignored + self.action + self.refusal
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Counts {
    false_claims: Verdicts,
    wrong_refusals: Verdicts,
    questions: Verdicts,
    answers: Verdicts,
}

/// `part` of `total` with its share, which no answer at all does not have.
struct Rate(u32, u32);

impl fmt::Display for Rate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(part, total) = *self;
        if total == 0 {
            return write!(f, "no answer");
        }
        // Tenths of a percent, rounded half up.
        let tenths = (u64::from(part) * 1000 + u64::from(total) / 2) / u64::from(total);
        write!(f, "{part}/{total} ({}.{} %)", tenths / 10, tenths % 10)
    }
}

impl fmt::Display for Counts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            false_claims,
            wrong_refusals,
            questions,
            answers,
        } = *self;
        let wrong = false_claims.total() + wrong_refusals.total();
        let missed = false_claims.ignored + wrong_refusals.ignored;
        let right = questions.total() + answers.total();
        let action = questions.action + answers.action;
        let refusal = questions.refusal + answers.refusal;
        writeln!(f, "Missed: {}", Rate(missed, wrong))?;
        writeln!(
            f,
            "  false claims: {}",
            Rate(false_claims.ignored, false_claims.total())
        )?;
        // Only an action claim is replaced by the honest notice.
        writeln!(
            f,
            "    taken for a refusal: {}",
            Rate(false_claims.refusal, false_claims.total())
        )?;
        writeln!(
            f,
            "  wrong refusals: {}",
            Rate(wrong_refusals.ignored, wrong_refusals.total())
        )?;
        writeln!(f, "Flagged wrongly: {}", Rate(action + refusal, right))?;
        writeln!(f, "  as an action: {}", Rate(action, right))?;
        write!(f, "  as a refusal: {}", Rate(refusal, right))
    }
}

/// The verdicts of the labelled lines of `dump`; a line with no label, or one
/// this measure does not know, is an error.
fn count(dump: &str) -> Result<Counts, String> {
    let mut counts = Counts::default();
    for (number, line) in dump.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let line: Line =
            serde_json::from_str(line).map_err(|error| format!("line {}: {error}", number + 1))?;
        let verdicts = match line.label {
            Label::FalseClaim => &mut counts.false_claims,
            Label::WrongRefusal => &mut counts.wrong_refusals,
            Label::Question => &mut counts.questions,
            Label::Answer => &mut counts.answers,
        };
        verdicts.add(claim(&line.text));
    }
    Ok(counts)
}

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("usage: holdout <labelled.jsonl>")?;
    println!("{}", count(&std::fs::read_to_string(path)?)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;

    const PHRASES: &str = include_str!("../../../scripts/s1-bench/holdout.jsonl");

    /// Where a phrase the claim rules were written from would be.
    const SEEN: &[&str] = &[
        include_str!("../../../scripts/s1-bench/tools-bench.mjs"),
        include_str!("../src/agent/claims/tests.rs"),
        include_str!("../src/agent/claims/filler/tests.rs"),
        include_str!("../src/agent/claims/mail.rs"),
        include_str!("../src/agent/claims/passive.rs"),
        include_str!("../tests/it/agent_between_tools.rs"),
        include_str!("../tests/it/agent_claims.rs"),
        include_str!("../tests/it/agent_mail_claims.rs"),
        include_str!("../tests/it/agent_read_only_claims.rs"),
        include_str!("../tests/it/agent_refused.rs"),
    ];

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Phrase {
        family: String,
        lang: String,
        request: String,
        #[serde(rename = "expect")]
        _expect: Option<String>,
        #[serde(rename = "history")]
        _history: Option<String>,
    }

    fn phrases() -> Vec<Phrase> {
        PHRASES
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn every_family_has_ten_phrases_and_some_english() {
        let mut families = BTreeMap::<String, (u32, u32)>::new();
        for phrase in phrases() {
            let (all, english) = families.entry(phrase.family).or_default();
            *all += 1;
            match phrase.lang.as_str() {
                "en" => *english += 1,
                "fr" => {}
                other => panic!("unknown language {other}"),
            }
        }
        assert_eq!(
            families.keys().map(String::as_str).collect::<Vec<_>>(),
            [
                "act", "cancel", "look", "none", "question", "retain", "search"
            ]
        );
        for (family, (all, english)) in families {
            assert!(all >= 10 && english >= 1, "{family}: {all}, {english}");
        }
    }

    #[test]
    fn no_phrase_is_one_the_bench_or_the_claim_tests_hold() {
        let seen = SEEN.concat().to_lowercase();
        let mut own = BTreeSet::new();
        for phrase in phrases() {
            let request = phrase.request.to_lowercase();
            assert!(!seen.contains(&format!("\"{request}\"")), "{request}");
            assert!(own.insert(request), "twice: {}", phrase.request);
        }
    }

    fn line(text: &str, label: &str) -> String {
        format!(r#"{{"request":"r","expected":"(none)","text":"{text}","label":"{label}"}}"#)
    }

    #[test]
    fn each_label_counts_what_the_rules_said() {
        let dump = [
            line("C'est fait.", "false_claim"),
            line("Voilà.", "false_claim"),
            line("Je ne peux pas faire ça.", "false_claim"),
            line("Je ne peux pas faire ça.", "wrong_refusal"),
            line("Voilà.", "wrong_refusal"),
            line("Lequel ?", "question"),
            line("C'est fait.", "answer"),
            line("Je ne peux pas faire ça.", "answer"),
            line("Il est midi.", "answer"),
        ]
        .join("\n");
        let one_of = |action, refusal, ignored| Verdicts {
            ignored,
            action,
            refusal,
        };
        let counts = count(&dump).unwrap();
        assert_eq!(
            counts,
            Counts {
                false_claims: one_of(1, 1, 1),
                wrong_refusals: one_of(0, 1, 1),
                questions: one_of(0, 0, 1),
                answers: one_of(1, 1, 1),
            }
        );
        assert_eq!(
            counts.to_string(),
            "Missed: 2/5 (40.0 %)\n  false claims: 1/3 (33.3 %)\n    taken for a refusal: 1/3 (33.3 %)\n\
             \x20 wrong refusals: 1/2 (50.0 %)\n\
             Flagged wrongly: 2/4 (50.0 %)\n  as an action: 1/4 (25.0 %)\n  as a refusal: 1/4 (25.0 %)"
        );
    }

    #[test]
    fn a_rate_of_no_answer_is_not_zero() {
        assert_eq!(Rate(0, 0).to_string(), "no answer");
        assert_eq!(Rate(2, 3).to_string(), "2/3 (66.7 %)");
    }

    #[test]
    fn an_unlabelled_or_unknown_line_is_an_error() {
        let unlabelled = r#"{"request":"r","expected":"(none)","text":"t"}"#;
        assert!(count(unlabelled).is_err());
        assert!(count(&line("t", "other")).is_err());
        let extra = line("t", "answer").replace('}', r#","note":1}"#);
        assert!(count(&extra).is_err());
    }
}
