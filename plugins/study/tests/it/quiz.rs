//! The oral quiz through the MCP server: the plugin keeps the questions, the
//! current one and the score, one question per turn.

use crate::support::session::{run, start, text};

use jarvis_protocol::ToolOutcome;
use serde_json::{Value, json};

fn questions() -> Value {
    json!([
        {
            "question": "En quelle année a eu lieu la prise de la Bastille ?",
            "answer": "1789",
            "explanation": "La Révolution française commence en 1789."
        },
        {
            "question": "Qui a écrit Les Misérables ?",
            "answer": "Victor Hugo"
        }
    ])
}

async fn start_quiz(session: &dyn jarvis_protocol::McpSession) -> jarvis_protocol::ToolResult {
    run(
        session,
        "study.quiz_start",
        json!({ "quizId": "histoire-1", "questions": questions() }),
    )
    .await
}

/// The facts a result gives, read back from its JSON.
fn facts(result: &jarvis_protocol::ToolResult) -> Value {
    assert_eq!(result.outcome, ToolOutcome::Done, "{result:?}");
    serde_json::from_str(text(result)).expect("JSON facts")
}

#[tokio::test]
async fn a_quiz_is_asked_one_question_per_turn_and_scored() {
    let session = start().await;
    let started = start_quiz(session.as_ref()).await;
    assert_eq!(
        facts(&started),
        json!({
            "quizId": "histoire-1",
            "total": 2,
            "question": "En quelle année a eu lieu la prise de la Bastille ?",
        }),
        "the question does not give the answer"
    );

    let wrong = run(
        session.as_ref(),
        "study.quiz_answer",
        json!({ "quizId": "histoire-1", "correct": false }),
    )
    .await;
    assert_eq!(
        facts(&wrong),
        json!({
            "quizId": "histoire-1",
            "correct": false,
            "score": 0,
            "asked": 1,
            "total": 2,
            "expectedAnswer": "1789",
            "explanation": "La Révolution française commence en 1789.",
            "nextQuestion": "Qui a écrit Les Misérables ?",
        })
    );

    let right = run(
        session.as_ref(),
        "study.quiz_answer",
        json!({ "quizId": "histoire-1", "correct": true }),
    )
    .await;
    let right = facts(&right);
    assert_eq!(right["score"], 1, "{right}");
    assert_eq!(right["nextQuestion"], Value::Null, "{right}");

    let score = run(
        session.as_ref(),
        "study.quiz_score",
        json!({ "quizId": "histoire-1" }),
    )
    .await;
    assert_eq!(score.outcome, ToolOutcome::Done, "{score:?}");
    let body = text(&score);
    assert!(
        body.contains("2 of 2 questions answered, 1 correct"),
        "{body}"
    );
    assert!(body.contains("The quiz is finished."), "{body}");
    assert!(body.contains("the expected answer is \"1789\""), "{body}");
    session.stop().await;
}

#[tokio::test]
async fn a_quiz_in_progress_is_not_replaced() {
    let session = start().await;
    let started = start_quiz(session.as_ref()).await;
    assert_eq!(started.outcome, ToolOutcome::Done, "{started:?}");
    let again = start_quiz(session.as_ref()).await;
    assert_eq!(again.outcome, ToolOutcome::Failed, "{again:?}");
    assert!(text(&again).contains("already in progress"), "{again:?}");
    session.stop().await;
}

#[tokio::test]
async fn an_unknown_quiz_is_refused() {
    let session = start().await;
    let result = run(
        session.as_ref(),
        "study.quiz_answer",
        json!({ "quizId": "nothing", "correct": true }),
    )
    .await;
    assert_eq!(result.outcome, ToolOutcome::Failed, "{result:?}");
    assert!(text(&result).contains("no quiz has the id"), "{result:?}");
    session.stop().await;
}

#[tokio::test]
async fn a_quiz_past_ten_questions_is_refused() {
    let session = start().await;
    let questions: Vec<Value> = (1..=11)
        .map(|number| {
            json!({
                "question": format!("Question {number} ?"),
                "answer": format!("Réponse {number}")
            })
        })
        .collect();
    let result = run(
        session.as_ref(),
        "study.quiz_start",
        json!({ "quizId": "trop-long", "questions": questions }),
    )
    .await;
    assert_eq!(result.outcome, ToolOutcome::Failed, "{result:?}");
    assert!(text(&result).contains("1 to 10 questions"), "{result:?}");
    session.stop().await;
}
