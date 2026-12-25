//! The questions the model composed, trimmed and checked.

use serde::Deserialize;

use crate::error::StudyError;
use crate::sheet::Budget;

/// The most questions one quiz may hold: 10, the quiz of the spec's
/// acceptance criterion (spec §6.4.5, EF-24), one question per turn.
pub const MAX_QUESTIONS: usize = 10;

/// The most text a quiz may hold, its id and every question, answer and
/// explanation together: 32 KiB, proposed, the revision sheet's limit.
const MAX_QUIZ_BYTES: usize = 32 * 1024;

/// One question of a quiz, as the model composed it.
#[expect(
    clippy::struct_field_names,
    reason = "`question` and `answer` are the names the model writes in the tool's arguments"
)]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Question {
    /// What the model asks aloud.
    pub(crate) question: String,
    /// The answer the model judges against.
    pub(crate) answer: String,
    /// Why the answer is that one, said with the correction.
    pub(crate) explanation: Option<String>,
}

/// A quiz id, trimmed and checked.
pub(super) fn checked_id(id: &str) -> Result<String, StudyError> {
    let id = id.trim();
    if id.is_empty() {
        return Err(StudyError::Invalid("the quiz id is empty".to_owned()));
    }
    // Bounded here, not at the start only: an unknown id is said back.
    Budget::new("quiz", MAX_QUIZ_BYTES).take(id)?;
    if id.chars().any(char::is_control) {
        return Err(StudyError::Invalid(
            "the quiz id holds a control character".to_owned(),
        ));
    }
    // A copy of the trimmed id only: the caller keeps what it was given.
    Ok(id.to_owned())
}

/// The questions of a new quiz, trimmed and checked; its `id` counts in the
/// quiz's text.
pub(super) fn checked_questions(
    id: &str,
    questions: Vec<Question>,
) -> Result<Vec<Question>, StudyError> {
    if questions.is_empty() || questions.len() > MAX_QUESTIONS {
        return Err(StudyError::Invalid(format!(
            "a quiz holds 1 to {MAX_QUESTIONS} questions"
        )));
    }
    let mut budget = Budget::new("quiz", MAX_QUIZ_BYTES);
    budget.take(id)?;
    questions
        .into_iter()
        .enumerate()
        .map(|(index, question)| checked_question(index + 1, question, &mut budget))
        .collect()
}

/// One question, trimmed and checked; `number` is its 1-based place.
fn checked_question(
    number: usize,
    mut question: Question,
    budget: &mut Budget,
) -> Result<Question, StudyError> {
    question.question = question.question.trim().to_owned();
    question.answer = question.answer.trim().to_owned();
    if question.question.is_empty() {
        return Err(StudyError::Invalid(format!(
            "question {number} has no question"
        )));
    }
    if question.answer.is_empty() {
        return Err(StudyError::Invalid(format!(
            "question {number} has no expected answer"
        )));
    }
    question.explanation = question
        .explanation
        .map(|explanation| explanation.trim().to_owned())
        .filter(|explanation| !explanation.is_empty());
    budget.take(&question.question)?;
    budget.take(&question.answer)?;
    if let Some(explanation) = &question.explanation {
        budget.take(explanation)?;
    }
    Ok(question)
}
