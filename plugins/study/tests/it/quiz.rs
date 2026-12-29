//! The oral quiz through the MCP server: the plugin keeps the questions, the
//! current one and the score, one question per turn.

use crate::support::session::{run, run_in, start, text};

use jarvis_protocol::{Awaits, Lang, ToolOutcome};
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

#[tokio::test]
async fn the_quiz_declares_the_answer_it_waits_for() {
    let session = start().await;
    let awaits = |question: &str| {
        Some(Awaits {
            tool: "study.quiz_answer".to_owned(),
            arguments: json!({ "quizId": "histoire-1" }),
            question: Some(question.to_owned()),
        })
    };
    let first = awaits("En quelle année a eu lieu la prise de la Bastille ?");
    let started = start_quiz(session.as_ref()).await;
    assert_eq!(started.awaits, first);
    let score = json!({ "quizId": "histoire-1" });
    let read = run(session.as_ref(), "study.quiz_score", score.clone()).await;
    assert_eq!(read.awaits, first);
    let right = json!({ "quizId": "histoire-1", "correct": true });
    let second = run(session.as_ref(), "study.quiz_answer", right.clone()).await;
    assert_eq!(second.awaits, awaits("Qui a écrit Les Misérables ?"));
    let last = run(session.as_ref(), "study.quiz_answer", right).await;
    assert_eq!(last.awaits, None, "no question remains");
    let read = run(session.as_ref(), "study.quiz_score", score).await;
    assert_eq!(read.awaits, None);
    session.stop().await;
}

#[tokio::test]
async fn a_quiz_is_asked_one_question_per_turn_and_scored() {
    let session = start().await;
    let started = start_quiz(session.as_ref()).await;
    assert_eq!(started.outcome, ToolOutcome::Done, "{started:?}");
    let body = text(&started);
    assert!(body.contains("2 questions"), "{body}");
    assert!(
        body.contains(
            "Ask question 1 alone, in one short sentence, and nothing else: En quelle année"
        ),
        "{body}"
    );
    assert!(
        !body.contains("1789"),
        "the spoken question does not give the answer: {body}"
    );

    let wrong = run(
        session.as_ref(),
        "study.quiz_answer",
        json!({ "quizId": "histoire-1", "correct": false }),
    )
    .await;
    assert_eq!(wrong.outcome, ToolOutcome::Done, "{wrong:?}");
    let body = text(&wrong);
    assert!(
        body.contains("« Pas tout à fait : 1789, La Révolution française commence en 1789. »"),
        "{body}"
    );
    assert!(
        body.contains("question 2 of 2 alone, in one short sentence: Qui a écrit"),
        "{body}"
    );

    let right = run(
        session.as_ref(),
        "study.quiz_answer",
        json!({ "quizId": "histoire-1", "correct": true }),
    )
    .await;
    assert_eq!(right.outcome, ToolOutcome::Done, "{right:?}");
    let body = text(&right);
    assert!(body.contains("« Juste. »"), "{body}");
    assert!(body.contains("The quiz is over: 1 of 2 right."), "{body}");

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
async fn an_answer_to_a_request_in_english_is_said_in_english() {
    let session = start().await;
    let started = start_quiz(session.as_ref()).await;
    assert_eq!(started.outcome, ToolOutcome::Done, "{started:?}");
    let right = run_in(
        session.as_ref(),
        Lang::En,
        "study.quiz_answer",
        json!({ "quizId": "histoire-1", "correct": true }),
    )
    .await;
    assert!(text(&right).contains("« Correct. »"), "{right:?}");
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
