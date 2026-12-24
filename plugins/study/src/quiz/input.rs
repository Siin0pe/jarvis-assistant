//! The questions the model composed, trimmed and checked.

use serde::Deserialize;

use crate::error::StudyError;

/// The most questions one quiz may hold: 10, the quiz of the spec's
/// acceptance criterion (spec §6.4.5, EF-24), one question per turn.
pub const MAX_QUESTIONS: usize = 10;

/// The longest quiz id: 64 characters, proposed.
const MAX_QUIZ_ID_CHARS: usize = 64;

/// The longest question: 300 characters, proposed: a question said aloud in
/// one short sentence.
const MAX_QUESTION_CHARS: usize = 300;

/// The longest expected answer: 200 characters, proposed: a short answer
/// the correction says in one sentence.
const MAX_EXPECTED_CHARS: usize = 200;

/// The longest explanation: 200 characters, proposed: half a sentence after
/// the expected answer, never a paragraph.
const MAX_EXPLANATION_CHARS: usize = 200;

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
    if id.chars().count() > MAX_QUIZ_ID_CHARS {
        return Err(StudyError::Invalid(format!(
            "the quiz id is longer than {MAX_QUIZ_ID_CHARS} characters"
        )));
    }
    if id.chars().any(char::is_control) {
        return Err(StudyError::Invalid(
            "the quiz id holds a control character".to_owned(),
        ));
    }
    // A copy of the trimmed id only: the caller keeps what it was given.
    Ok(id.to_owned())
}

/// The questions of a new quiz, trimmed and checked.
pub(super) fn checked_questions(questions: Vec<Question>) -> Result<Vec<Question>, StudyError> {
    if questions.is_empty() || questions.len() > MAX_QUESTIONS {
        return Err(StudyError::Invalid(format!(
            "a quiz holds 1 to {MAX_QUESTIONS} questions"
        )));
    }
    questions
        .into_iter()
        .enumerate()
        .map(|(index, question)| checked_question(index + 1, question))
        .collect()
}

/// One question, trimmed and checked; `number` is its 1-based place.
fn checked_question(number: usize, mut question: Question) -> Result<Question, StudyError> {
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
    if question.question.chars().count() > MAX_QUESTION_CHARS {
        return Err(StudyError::Invalid(format!(
            "question {number} is longer than {MAX_QUESTION_CHARS} characters: ask it in one short sentence"
        )));
    }
    if question.answer.chars().count() > MAX_EXPECTED_CHARS {
        return Err(StudyError::Invalid(format!(
            "the answer of question {number} is longer than {MAX_EXPECTED_CHARS} characters: keep a short answer"
        )));
    }
    question.explanation = question
        .explanation
        .map(|explanation| explanation.trim().to_owned())
        .filter(|explanation| !explanation.is_empty());
    if let Some(explanation) = &question.explanation
        && explanation.chars().count() > MAX_EXPLANATION_CHARS
    {
        return Err(StudyError::Invalid(format!(
            "the explanation of question {number} is longer than {MAX_EXPLANATION_CHARS} characters: keep half a sentence"
        )));
    }
    Ok(question)
}
