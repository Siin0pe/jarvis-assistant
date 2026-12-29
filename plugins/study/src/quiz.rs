//! The oral quiz: the questions the model composed, the current one and the
//! score, kept in memory under a quiz id, with a bounded number of quizzes.

use std::fmt::Write as _;

use jarvis_protocol::{Awaits, Lang, MessageArgs};
use serde_json::json;

use crate::document::say;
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
    /// Starts a quiz under `id` with `questions`, and returns the first one.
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
        let first = &questions[0].question;
        let reply = format!(
            "Quiz {id:?} started, {total} question{}. Ask question 1 alone, in one short \
             sentence, and nothing else: {first} Then call study.quiz_answer with the user's \
             answer before you judge it aloud.",
            plural(total)
        );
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
    /// question, counts it, and returns the correction and the next question.
    /// The examples of what to say are in `lang`, the request's.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when no quiz has that id or the quiz is
    /// finished.
    pub(crate) fn answer(
        &mut self,
        id: &str,
        was_correct: bool,
        lang: Lang,
    ) -> Result<String, StudyError> {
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
        let total = quiz.questions.len();
        let score = quiz.correct;
        let mut text = if was_correct {
            format!(
                "Right. Say only that it is right, in two words of the user's language (« {} »).",
                say(lang, "quiz-say-right", &MessageArgs::new())
            )
        } else {
            let mut correction = question.answer.clone();
            if let Some(explanation) = &question.explanation {
                write!(correction, ", {explanation}").ok();
            }
            let args = MessageArgs::new().text("correction", &correction);
            format!(
                "Wrong. Say only, in one sentence of the user's language, that it is not quite \
                 right and the answer (« {} »).",
                say(lang, "quiz-say-wrong", &args)
            )
        };
        if let Some(next) = quiz.questions.get(quiz.next) {
            write!(
                text,
                " Then ask question {} of {total} alone, in one short sentence: {}",
                quiz.next + 1,
                next.question
            )
            .ok();
        } else {
            let (right, asked) = (score.to_string(), total.to_string());
            let args = MessageArgs::new()
                .text("score", &right)
                .text("total", &asked);
            write!(
                text,
                " The quiz is over: {score} of {total} right. Then say the score in one \
                 sentence (« {} »), and nothing else.",
                say(lang, "quiz-say-score", &args)
            )
            .ok();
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

    /// The answer the quiz `id` waits for, while a question of it remains:
    /// its `tool` takes it, with the quiz's id.
    pub(crate) fn awaits(&self, id: &str, tool: &str) -> Option<Awaits> {
        let id = checked_id(id).ok()?;
        let quiz = &self.quizzes[self.position(&id)?];
        let question = quiz.questions.get(quiz.next)?;
        Some(Awaits {
            tool: tool.to_owned(),
            arguments: json!({ "quizId": quiz.id }),
            question: Some(question.question.clone()),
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
    use jarvis_protocol::Lang;

    use super::{MAX_QUESTIONS, MAX_QUIZZES, Question, QuizStore, StudyError};

    fn question(number: usize) -> Question {
        Question {
            question: format!("Question {number}?"),
            answer: format!("Answer {number}"),
            explanation: None,
        }
    }

    #[test]
    fn the_examples_to_say_are_in_the_language_of_the_request() {
        for (lang, right, wrong, score) in [
            (Lang::En, "Correct.", "Not quite: ", "1 out of 2."),
            (Lang::Fr, "Juste.", "Pas tout à fait : ", "1 sur 2."),
        ] {
            let mut store = QuizStore::default();
            let questions = serde_json::from_value(serde_json::json!([
                { "question": "A?", "answer": "a" },
                { "question": "B?", "answer": "b" }
            ]))
            .expect("questions");
            store.start("q", questions).expect("a quiz");
            let first = store.answer("q", true, lang).expect("the answer counts");
            assert!(first.contains(&format!("« {right} »")), "{first}");
            let last = store.answer("q", false, lang).expect("the answer counts");
            assert!(last.contains(&format!("« {wrong}b »")), "{last}");
            assert!(last.contains(&format!("« {score} »")), "{last}");
        }
    }

    #[test]
    fn a_quiz_asks_one_question_at_a_time_and_counts_the_answers() {
        let mut store = QuizStore::default();
        let started = store
            .start("chapter-3", vec![question(1), question(2)])
            .expect("the quiz starts");
        assert!(
            started.contains(
                "Ask question 1 alone, in one short sentence, and nothing else: Question 1?"
            ),
            "{started}"
        );
        assert!(!started.contains("Answer 1"), "{started}");
        let wrong = store
            .answer("chapter-3", false, Lang::Fr)
            .expect("the answer counts");
        assert!(wrong.contains("« Pas tout à fait : Answer 1 »"), "{wrong}");
        assert!(
            !wrong.contains("of 1 right"),
            "the score waits for the end: {wrong}"
        );
        assert!(
            wrong.contains("question 2 of 2 alone, in one short sentence: Question 2?"),
            "{wrong}"
        );
        let right = store
            .answer("chapter-3", true, Lang::Fr)
            .expect("the answer counts");
        assert!(right.contains("« Juste. »"), "{right}");
        assert!(right.contains("The quiz is over: 1 of 2 right."), "{right}");
        assert!(right.contains("« 1 sur 2. »"), "{right}");
    }

    #[test]
    fn the_answer_is_awaited_while_a_question_remains() {
        let mut store = QuizStore::default();
        store
            .start("chapter-3", vec![question(1), question(2)])
            .expect("the quiz starts");
        let asked = |store: &QuizStore| {
            store
                .awaits(" chapter-3 ", "study.quiz_answer")
                .and_then(|awaits| awaits.question)
        };
        assert_eq!(asked(&store).as_deref(), Some("Question 1?"));
        store
            .answer("chapter-3", true, Lang::Fr)
            .expect("the answer counts");
        assert_eq!(asked(&store).as_deref(), Some("Question 2?"));
        store
            .answer("chapter-3", true, Lang::Fr)
            .expect("the answer counts");
        assert_eq!(asked(&store), None);
        assert_eq!(store.awaits("nothing", "study.quiz_answer"), None);
    }

    #[test]
    fn a_wrong_answer_s_correction_holds_its_explanation_in_one_sentence() {
        let mut store = QuizStore::default();
        let mut explained = question(1);
        explained.explanation = Some("le début de la Révolution".to_owned());
        store
            .start("chapter-3", vec![explained, question(2)])
            .expect("the quiz starts");
        let wrong = store
            .answer("chapter-3", false, Lang::Fr)
            .expect("the answer counts");
        assert!(
            wrong.contains("« Pas tout à fait : Answer 1, le début de la Révolution »"),
            "{wrong}"
        );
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
            store
                .answer(&id, true, Lang::Fr)
                .expect_err("the id is refused"),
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
        store
            .answer("chapter-3", false, Lang::Fr)
            .expect("the answer counts");
        store
            .answer("chapter-3", true, Lang::Fr)
            .expect("the answer counts");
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
        store
            .answer("chapter-3", true, Lang::Fr)
            .expect("the answer counts");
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
            .answer("nothing", true, Lang::Fr)
            .expect_err("an unknown quiz is refused");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        store
            .start("chapter-3", vec![question(1)])
            .expect("the quiz starts");
        store
            .answer("chapter-3", true, Lang::Fr)
            .expect("the answer counts");
        let error = store
            .answer("chapter-3", true, Lang::Fr)
            .expect_err("a finished quiz takes no answer");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
    }
}
