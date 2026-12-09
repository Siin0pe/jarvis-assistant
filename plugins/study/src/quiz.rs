//! The oral quiz: the questions the model composed, the current one and the
//! score, kept in memory under a quiz id, with a bounded number of quizzes.

use std::fmt::Write as _;

use serde::Deserialize;

use crate::error::StudyError;

/// The most questions one quiz may hold: 10, the quiz of the spec's
/// acceptance criterion (spec §6.4.5, EF-24), one question per turn.
pub const MAX_QUESTIONS: usize = 10;

/// The most quizzes kept at once: 16, proposed (JAR-34). A new quiz past the
/// bound evicts the least recently used one, which then answers as unknown.
pub const MAX_QUIZZES: usize = 16;

/// The longest quiz id: 64 characters, proposed (JAR-34).
const MAX_QUIZ_ID_CHARS: usize = 64;

/// The longest question: 1,000 characters, proposed (JAR-34).
const MAX_QUESTION_CHARS: usize = 1_000;

/// The longest expected answer: 1,000 characters, proposed (JAR-34).
const MAX_EXPECTED_CHARS: usize = 1_000;

/// The longest explanation: 1,000 characters, proposed (JAR-34).
const MAX_EXPLANATION_CHARS: usize = 1_000;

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

/// The quizzes kept in memory, the least recently used first.
#[derive(Debug, Default)]
pub(crate) struct QuizStore {
    /// At most [`MAX_QUIZZES`], each at most [`MAX_QUESTIONS`] questions.
    quizzes: Vec<Quiz>,
}

/// One quiz in progress or finished.
#[derive(Debug)]
struct Quiz {
    /// The id the model names it by.
    id: String,
    /// The questions, in the order they are asked.
    questions: Vec<Question>,
    /// The index of the question to ask, which is also the number answered.
    next: usize,
    /// How many answers were right.
    correct: usize,
    /// The indexes of the questions answered wrong, to revise.
    missed: Vec<usize>,
}

impl QuizStore {
    /// Starts a quiz under `id` with `questions`, and returns the first one.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when the id is empty or past its limit, when a
    /// quiz under that id is still in progress, when the quiz holds no
    /// question or more than [`MAX_QUESTIONS`], or when a question, its
    /// answer or its explanation is empty or past its limit.
    pub(crate) fn start(
        &mut self,
        id: &str,
        questions: Vec<Question>,
    ) -> Result<String, StudyError> {
        let id = checked_id(id)?;
        if let Some(index) = self.position(&id) {
            if self.quizzes[index].next < self.quizzes[index].questions.len() {
                return Err(StudyError::Invalid(format!(
                    "a quiz with id {id:?} is already in progress; answer it or choose another id"
                )));
            }
            self.quizzes.remove(index);
        }
        let questions = checked_questions(questions)?;
        if self.quizzes.len() >= MAX_QUIZZES {
            self.quizzes.remove(0);
        }
        let total = questions.len();
        let first = questions[0].question.clone();
        self.quizzes.push(Quiz {
            id: id.clone(),
            questions,
            next: 0,
            correct: 0,
            missed: Vec::new(),
        });
        Ok(format!(
            "Quiz {id:?} started with {total} question{}. Question 1 of {total}: {first}",
            plural(total)
        ))
    }

    /// Records the model's judgment of the user's answer to the current
    /// question, counts it, and returns the correction and the next question.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when no quiz has that id or the quiz is
    /// finished.
    pub(crate) fn answer(&mut self, id: &str, was_correct: bool) -> Result<String, StudyError> {
        let id = checked_id(id)?;
        let index = self.position(&id).ok_or_else(|| unknown(&id))?;
        let quiz = &mut self.quizzes[index];
        let Some(question) = quiz.questions.get(quiz.next) else {
            return Err(StudyError::Invalid(format!(
                "the quiz {id:?} is finished; read its score or start a new quiz"
            )));
        };
        if was_correct {
            quiz.correct += 1;
        } else {
            quiz.missed.push(quiz.next);
        }
        quiz.next += 1;
        let answered = quiz.next;
        let total = quiz.questions.len();
        let score = quiz.correct;
        let mut text = if was_correct {
            "Correct.".to_owned()
        } else {
            format!("Not correct; the answer was {:?}.", question.answer)
        };
        if let Some(explanation) = &question.explanation {
            text.push(' ');
            text.push_str(explanation);
        }
        write!(text, " Score: {score} of {answered}.").ok();
        if let Some(next) = quiz.questions.get(quiz.next) {
            write!(
                text,
                " Question {} of {total}: {}",
                quiz.next + 1,
                next.question
            )
            .ok();
        } else {
            write!(text, " The quiz is finished: {score} of {total} correct.").ok();
        }
        self.touch(index);
        Ok(text)
    }

    /// The score of a quiz, the current question, and the questions answered
    /// wrong with their expected answers.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when no quiz has that id.
    pub(crate) fn score(&mut self, id: &str) -> Result<String, StudyError> {
        let id = checked_id(id)?;
        let index = self.position(&id).ok_or_else(|| unknown(&id))?;
        let quiz = &self.quizzes[index];
        let answered = quiz.next;
        let total = quiz.questions.len();
        let mut text = format!(
            "Quiz {id:?}: {answered} of {total} question{} answered, {} correct.",
            plural(total),
            quiz.correct
        );
        if let Some(question) = quiz.questions.get(answered) {
            write!(
                text,
                " Current question {} of {total}: {}",
                answered + 1,
                question.question
            )
            .ok();
        } else {
            text.push_str(" The quiz is finished.");
        }
        if !quiz.missed.is_empty() {
            text.push_str(" To revise:");
            for &missed in &quiz.missed {
                let question = &quiz.questions[missed];
                write!(
                    text,
                    " Question {} ({:?}): the expected answer is {:?}.",
                    missed + 1,
                    question.question,
                    question.answer
                )
                .ok();
            }
        }
        self.touch(index);
        Ok(text)
    }

    /// The index of the quiz named `id`.
    fn position(&self, id: &str) -> Option<usize> {
        self.quizzes.iter().position(|quiz| quiz.id == id)
    }

    /// Marks the quiz at `index` as the most recently used.
    fn touch(&mut self, index: usize) {
        let quiz = self.quizzes.remove(index);
        self.quizzes.push(quiz);
    }
}

/// A quiz id, trimmed and checked.
fn checked_id(id: &str) -> Result<String, StudyError> {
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
    Ok(id.to_owned())
}

/// The questions of a new quiz, trimmed and checked.
fn checked_questions(questions: Vec<Question>) -> Result<Vec<Question>, StudyError> {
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
            "question {number} is longer than {MAX_QUESTION_CHARS} characters"
        )));
    }
    if question.answer.chars().count() > MAX_EXPECTED_CHARS {
        return Err(StudyError::Invalid(format!(
            "the answer of question {number} is longer than {MAX_EXPECTED_CHARS} characters"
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
            "the explanation of question {number} is longer than {MAX_EXPLANATION_CHARS} characters"
        )));
    }
    Ok(question)
}

/// What a quiz id no quiz holds gives.
fn unknown(id: &str) -> StudyError {
    StudyError::Invalid(format!(
        "no quiz has the id {id:?}; call study.quiz_start first"
    ))
}

/// The plural of « question » for `count`.
fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(number: usize) -> Question {
        Question {
            question: format!("Question {number}?"),
            answer: format!("Answer {number}"),
            explanation: None,
        }
    }

    #[test]
    fn a_quiz_asks_one_question_at_a_time_and_counts_the_answers() {
        let mut store = QuizStore::default();
        let started = store
            .start("chapter-3", vec![question(1), question(2)])
            .expect("the quiz starts");
        assert!(
            started.contains("Question 1 of 2: Question 1?"),
            "{started}"
        );
        assert!(!started.contains("Answer 1"), "{started}");
        let wrong = store.answer("chapter-3", false).expect("the answer counts");
        assert!(wrong.contains("the answer was \"Answer 1\""), "{wrong}");
        assert!(wrong.contains("Score: 0 of 1."), "{wrong}");
        assert!(wrong.contains("Question 2 of 2: Question 2?"), "{wrong}");
        let right = store.answer("chapter-3", true).expect("the answer counts");
        assert!(right.contains("Correct."), "{right}");
        assert!(right.contains("Score: 1 of 2."), "{right}");
        assert!(right.contains("finished: 1 of 2 correct"), "{right}");
    }

    #[test]
    fn a_wrong_answer_is_kept_to_revise() {
        let mut store = QuizStore::default();
        store
            .start("chapter-3", vec![question(1), question(2)])
            .expect("the quiz starts");
        store.answer("chapter-3", false).expect("the answer counts");
        store.answer("chapter-3", true).expect("the answer counts");
        let report = store.score("chapter-3").expect("the report reads");
        assert!(
            report.contains("2 of 2 questions answered, 1 correct"),
            "{report}"
        );
        assert!(
            report.contains("Question 1 (\"Question 1?\"): the expected answer is \"Answer 1\""),
            "{report}"
        );
        assert!(!report.contains("Question 2 (\"Question 2?\")"), "{report}");
    }

    #[test]
    fn a_quiz_in_progress_is_not_replaced_but_a_finished_one_is() {
        let mut store = QuizStore::default();
        store
            .start("chapter-3", vec![question(1)])
            .expect("the quiz starts");
        let error = store
            .start("chapter-3", vec![question(2)])
            .expect_err("a quiz in progress is kept");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        store.answer("chapter-3", true).expect("the answer counts");
        store
            .start("chapter-3", vec![question(2)])
            .expect("a finished quiz may start again");
    }

    #[test]
    fn the_least_recently_used_quiz_is_evicted_past_the_bound() {
        let mut store = QuizStore::default();
        for index in 0..=MAX_QUIZZES {
            store
                .start(&format!("q{index}"), vec![question(1)])
                .expect("the quiz starts");
        }
        assert_eq!(store.quizzes.len(), MAX_QUIZZES);
        let error = store.score("q0").expect_err("the oldest quiz is gone");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        store
            .score(&format!("q{MAX_QUIZZES}"))
            .expect("the newest quiz stays");
    }

    #[test]
    fn a_quiz_past_ten_questions_is_refused() {
        let mut store = QuizStore::default();
        let questions = (1..=MAX_QUESTIONS + 1).map(question).collect();
        let error = store
            .start("chapter-3", questions)
            .expect_err("eleven questions are refused");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
    }

    #[test]
    fn a_question_without_an_answer_is_refused() {
        let mut store = QuizStore::default();
        let mut broken = question(1);
        broken.answer = "  ".to_owned();
        let error = store
            .start("chapter-3", vec![broken])
            .expect_err("the question is refused");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        let error = store
            .start("  ", vec![question(1)])
            .expect_err("an empty id is refused");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
    }

    #[test]
    fn an_unknown_quiz_or_a_finished_one_is_refused() {
        let mut store = QuizStore::default();
        let error = store
            .answer("nothing", true)
            .expect_err("an unknown quiz is refused");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        store
            .start("chapter-3", vec![question(1)])
            .expect("the quiz starts");
        store.answer("chapter-3", true).expect("the answer counts");
        let error = store
            .answer("chapter-3", true)
            .expect_err("a finished quiz takes no answer");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
    }
}
