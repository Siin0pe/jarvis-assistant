//! The schemas of the quiz tools: the model asks one short question at a
//! time and lets the plugin keep the score.

use rmcp::model::Tool;

use crate::quiz;

use super::names::{QUIZ_ANSWER, QUIZ_SCORE, QUIZ_START};

/// The schema of `study.quiz_start`.
pub(super) fn quiz_start() -> Tool {
    Tool::new(
        QUIZ_START,
        concat!(
            "Start an oral quiz of up to ten short questions on the course you read. The plugin ",
            "keeps the questions and the score; you ask one question at a time, in one short ",
            "sentence, and wait for the user's answer. Each question holds 'question' (one short ",
            "sentence), its expected 'answer' (a few words) and an optional 'explanation' (half a ",
            "sentence). Never say an answer before the user gives theirs. A quiz under an id ",
            "still in progress is not replaced. Example: ",
            r#"{"quizId": "pointeurs-1", "questions": [{"question": "Que contient un pointeur ?", "#,
            r#""answer": "Une adresse", "explanation": "celle d'une variable"}, {"question": "#,
            r#""Quel opérateur donne l'adresse de x ?", "answer": "&x"}]}"#
        ),
        rmcp::object!({
            "type": "object",
            "properties": {
                "quizId": {
                    "type": "string",
                    "description": "The id the quiz is kept under."
                },
                "questions": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": quiz::MAX_QUESTIONS,
                    "items": {
                        "type": "object",
                        "properties": {
                            "question": {
                                "type": "string",
                                "description": "The question the model asks aloud."
                            },
                            "answer": {
                                "type": "string",
                                "description": "The expected answer, which the model judges against."
                            },
                            "explanation": {
                                "type": "string",
                                "description": "Why the answer is that one, said with the correction."
                            }
                        },
                        "required": ["question", "answer"],
                        "additionalProperties": false
                    }
                }
            },
            "required": ["quizId", "questions"],
            "additionalProperties": false
        }),
    )
}

/// The schema of `study.quiz_answer`.
pub(super) fn quiz_answer() -> Tool {
    Tool::new(
        QUIZ_ANSWER,
        "Count the user's answer to the current quiz question: 'correct' is whether it is \
         right against the expected answer (the meaning counts, not the exact words). Call it \
         for every answer before you say anything, then say only what it returns: a two-word \
         verdict or a one-sentence correction, then the next question. Never add a paragraph.",
        rmcp::object!({
            "type": "object",
            "properties": {
                "quizId": {
                    "type": "string",
                    "description": "The quiz's id."
                },
                "correct": {
                    "type": "boolean",
                    "description": "Whether the user's answer is right."
                }
            },
            "required": ["quizId", "correct"],
            "additionalProperties": false
        }),
    )
}

/// The schema of `study.quiz_score`.
pub(super) fn quiz_score() -> Tool {
    Tool::new(
        QUIZ_SCORE,
        "Read a quiz's score: the questions answered, the correct ones, the \
         current question, and the questions to revise with their expected \
         answers.",
        rmcp::object!({
            "type": "object",
            "properties": {
                "quizId": {
                    "type": "string",
                    "description": "The quiz's id."
                }
            },
            "required": ["quizId"],
            "additionalProperties": false
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::quiz_start;
    use crate::quiz::{Question, QuizStore};

    #[test]
    fn the_quiz_s_example_is_a_valid_call() {
        let description = quiz_start().description.expect("a description");
        let (_, example) = description
            .split_once("Example: ")
            .expect("the description ends with an example");
        let mut call: serde_json::Value =
            serde_json::from_str(example).expect("the example parses");
        let questions: Vec<Question> =
            serde_json::from_value(call["questions"].take()).expect("the questions parse");
        QuizStore::default()
            .start(call["quizId"].as_str().expect("an id"), questions)
            .expect("the example starts a quiz");
    }
}
