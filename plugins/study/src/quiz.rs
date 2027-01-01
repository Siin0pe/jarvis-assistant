//! The oral quiz: the questions the model composed, the current one and the
//! score, kept in memory under a quiz id, with a bounded number of quizzes.

use std::fmt::Write as _;

use serde_json::json;

use crate::error::StudyError;

mod input;

pub use self::input::MAX_QUESTIONS;
pub(crate) use self::input::Question;
use self::input::{checked_id, checked_questions};

/// The most quizzes kept at once: 16, proposed. A new quiz past the
/// bound evicts the least recently used one, which then answers as unknown.
pub const MAX_QUIZZES: usize = 16;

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
    /// Starts a quiz under `id` with `questions`, and returns the first one,
    /// as JSON facts.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when the id is empty, when a quiz under that id
    /// is still in progress, when the quiz holds no question or more than
    /// [`MAX_QUESTIONS`], when a question or its answer is empty, or when the
    /// quiz's text is past its bound.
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
        let questions = checked_questions(&id, questions)?;
        if self.quizzes.len() >= MAX_QUIZZES {
            self.quizzes.remove(0);
        }
        let total = questions.len();
        let reply = json!({
            "quizId": id,
            "total": total,
            "question": questions[0].question,
        })
        .to_string();
        self.quizzes.push(Quiz {
            id,
            questions,
            next: 0,
            correct: 0,
            missed: Vec::new(),
        });
        Ok(reply)
    }

    /// Records the model's judgment of the user's answer to the current
    /// question, counts it, and returns as JSON facts the judgment, the score,
    /// the expected answer and the next question, `null` after the last.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when no quiz has that id or the quiz is
    /// finished.
    pub(crate) fn answer(&mut self, id: &str, was_correct: bool) -> Result<String, StudyError> {
        let id = checked_id(id)?;
        let index = self.position(&id).ok_or_else(|| self.unknown(&id))?;
        let quiz = &mut self.quizzes[index];
        let answered = quiz.next;
        if answered >= quiz.questions.len() {
            return Err(StudyError::Invalid(format!(
                "the quiz {id:?} is finished; read its score or start a new quiz"
            )));
        }
        if was_correct {
            quiz.correct += 1;
        } else {
            quiz.missed.push(answered);
        }
        quiz.next += 1;
        let question = &quiz.questions[answered];
        let reply = json!({
            "quizId": id,
            "correct": was_correct,
            "score": quiz.correct,
            "asked": quiz.next,
            "total": quiz.questions.len(),
            "expectedAnswer": question.answer,
            "explanation": question.explanation,
            "nextQuestion": quiz.questions.get(quiz.next).map(|next| &next.question),
        })
        .to_string();
        self.touch(index);
        Ok(reply)
    }

    /// The score of a quiz, the current question, and the questions answered
    /// wrong with their expected answers.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when no quiz has that id.
    pub(crate) fn score(&mut self, id: &str) -> Result<String, StudyError> {
        let id = checked_id(id)?;
        let index = self.position(&id).ok_or_else(|| self.unknown(&id))?;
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

    /// What a quiz id no quiz holds gives: it names the quiz in progress, the
    /// last one used, as the history may not give its id back (a start with
    /// long arguments is not replayed).
    fn unknown(&self, id: &str) -> StudyError {
        let running = self
            .quizzes
            .iter()
            .rev()
            .find(|quiz| quiz.next < quiz.questions.len());
        StudyError::Invalid(match running {
            Some(quiz) => format!(
                "no quiz has the id {id:?}; the quiz in progress is {:?}",
                quiz.id
            ),
            None => format!("no quiz has the id {id:?}; call study.quiz_start first"),
        })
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

/// The plural of « question » for `count`.
fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{MAX_QUESTIONS, MAX_QUIZZES, Question, QuizStore, StudyError};

    fn question(number: usize) -> Question {
        Question {
            question: format!("Question {number}?"),
            answer: format!("Answer {number}"),
            explanation: None,
        }
    }

    fn facts(reply: &str) -> Value {
        serde_json::from_str(reply).expect("JSON facts")
    }

    #[test]
    fn a_quiz_asks_one_question_at_a_time_and_counts_the_answers() {
        let mut store = QuizStore::default();
        let started = store
            .start("chapter-3", vec![question(1), question(2)])
            .expect("the quiz starts");
        assert_eq!(
            facts(&started),
            json!({ "quizId": "chapter-3", "total": 2, "question": "Question 1?" })
        );
        let wrong = store.answer("chapter-3", false).expect("the answer counts");
        assert_eq!(
            facts(&wrong),
            json!({
                "quizId": "chapter-3",
                "correct": false,
                "score": 0,
                "asked": 1,
                "total": 2,
                "expectedAnswer": "Answer 1",
                "explanation": null,
                "nextQuestion": "Question 2?",
            })
        );
        let right = store.answer("chapter-3", true).expect("the answer counts");
        assert_eq!(
            facts(&right),
            json!({
                "quizId": "chapter-3",
                "correct": true,
                "score": 1,
                "asked": 2,
                "total": 2,
                "expectedAnswer": "Answer 2",
                "explanation": null,
                "nextQuestion": null,
            })
        );
    }

    #[test]
    fn a_wrong_id_names_the_quiz_in_progress() {
        let mut store = QuizStore::default();
        store
            .start("finished", vec![question(1)])
            .expect("the quiz starts");
        store
            .start("chapter-3", vec![question(1)])
            .expect("the quiz starts");
        store.answer("finished", true).expect("the answer counts");
        let error = store
            .answer("guessed", true)
            .expect_err("an unknown quiz is refused");
        assert!(
            error.to_string().contains(r#"in progress is "chapter-3""#),
            "{error}"
        );
    }

    #[test]
    fn an_answer_gives_the_explanation_of_its_question() {
        let mut store = QuizStore::default();
        let mut explained = question(1);
        explained.explanation = Some("le début de la Révolution".to_owned());
        store
            .start("chapter-3", vec![explained])
            .expect("the quiz starts");
        let wrong = store.answer("chapter-3", false).expect("the answer counts");
        assert_eq!(facts(&wrong)["explanation"], "le début de la Révolution");
    }

    #[test]
    fn a_quiz_is_bounded_by_its_whole_text_not_by_field() {
        let mut store = QuizStore::default();
        let mut long = question(1);
        long.question = "x".repeat(301);
        store
            .start("chapter-3", vec![long])
            .expect("a long question fits in the quiz's text");

        // Each question is far below the bound, the ten of them are past it.
        let questions = (1..=MAX_QUESTIONS)
            .map(|number| {
                let mut long = question(number);
                long.explanation = Some("x".repeat(4 * 1024));
                long
            })
            .collect();
        let error = store
            .start("chapter-4", questions)
            .expect_err("the quiz's text is refused");
        assert!(error.to_string().contains("32 KiB"), "{error}");

        // The id fits alone, and leaves no room for the question.
        let error = store
            .start(&"x".repeat(32 * 1024 - 10), vec![question(1)])
            .expect_err("the id counts in the quiz's text");
        assert!(error.to_string().contains("32 KiB"), "{error}");

        let id = "x".repeat(32 * 1024 + 1);
        for error in [
            store.answer(&id, true).expect_err("the id is refused"),
            store.score(&id).expect_err("the id is refused"),
        ] {
            assert!(error.to_string().contains("32 KiB"), "{error}");
        }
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
