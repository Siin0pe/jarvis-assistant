//! The exercises writer through the MCP server: two documents of the same
//! template, the exercises and their separate correction.

use crate::support::session::{run, start, text};

use jarvis_protocol::ToolOutcome;
use serde_json::{Value, json};

fn exercises() -> Value {
    json!([
        {
            "level": "medium",
            "statement": "Write a function that swaps two integers.",
            "codeLanguage": "c",
            "answer": "Pass the addresses of both integers.",
            "answerCode": "void swap(int *a, int *b);",
            "pages": "page 4"
        },
        {
            "level": "easy",
            "statement": "What does the star declare?",
            "answer": "A pointer."
        }
    ])
}

#[tokio::test]
async fn the_exercises_and_their_correction_are_written_as_two_documents() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir
        .path()
        .join("exercices.pdf")
        .to_string_lossy()
        .into_owned();
    let session = start().await;
    let result = run(
        session.as_ref(),
        "study.write_exercises",
        json!({
            "path": path,
            "open": false,
            "language": "en",
            "title": "Pointers",
            "exercises": exercises()
        }),
    )
    .await;
    assert_eq!(result.outcome, ToolOutcome::Done, "{result:?}");
    assert!(
        text(&result).contains("and their correction to"),
        "{result:?}"
    );
    let correction = dir
        .path()
        .join("exercices-answers.pdf")
        .to_string_lossy()
        .into_owned();
    let read = run(
        session.as_ref(),
        "study.read_course",
        json!({ "path": path }),
    )
    .await;
    let body = text(&read);
    for expected in [
        "Easy",
        "Exercise 1",
        "What does the star declare?",
        "Intermediate",
        "Exercise 2",
    ] {
        assert!(body.contains(expected), "{expected:?} in {body}");
    }
    assert!(!body.contains("Pass the addresses"), "{body}");
    let read = run(
        session.as_ref(),
        "study.read_course",
        json!({ "path": correction }),
    )
    .await;
    let body = text(&read);
    for expected in [
        "Answers",
        "A pointer.",
        "Pass the addresses of both integers.",
        "swap(",
    ] {
        assert!(body.contains(expected), "{expected:?} in {body}");
    }
    session.stop().await;
}

#[tokio::test]
async fn an_exercise_without_an_answer_writes_neither_document() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir
        .path()
        .join("exercices.pdf")
        .to_string_lossy()
        .into_owned();
    let session = start().await;
    let result = run(
        session.as_ref(),
        "study.write_exercises",
        json!({
            "path": path,
            "open": false,
            "language": "fr",
            "title": "Chapitre 3",
            "exercises": [{ "level": "easy", "statement": "Une question", "answer": "  " }]
        }),
    )
    .await;
    assert_eq!(result.outcome, ToolOutcome::Failed, "{result:?}");
    assert!(text(&result).contains("has no answer"), "{result:?}");
    assert!(!std::path::Path::new(&path).exists());
    assert!(!dir.path().join("exercices-corrige.pdf").exists());
    session.stop().await;
}

#[tokio::test]
async fn an_existing_correction_is_never_replaced() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("maths.docx").to_string_lossy().into_owned();
    let correction = dir.path().join("maths-corrige.docx");
    std::fs::write(&correction, b"written by hand").expect("a correction");
    let session = start().await;
    let result = run(
        session.as_ref(),
        "study.write_exercises",
        json!({
            "path": path,
            "format": "docx",
            "open": false,
            "language": "fr",
            "title": "Chapitre 3",
            "exercises": exercises()
        }),
    )
    .await;
    assert_eq!(result.outcome, ToolOutcome::Failed, "{result:?}");
    assert!(text(&result).contains("correction_exists"), "{result:?}");
    assert_eq!(
        std::fs::read(&correction).expect("the correction reads"),
        b"written by hand"
    );
    assert!(!std::path::Path::new(&path).exists());
    session.stop().await;
}

#[tokio::test]
async fn a_path_that_does_not_suit_the_format_is_refused() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir
        .path()
        .join("exercices.txt")
        .to_string_lossy()
        .into_owned();
    let session = start().await;
    let result = run(
        session.as_ref(),
        "study.write_exercises",
        json!({
            "path": path,
            "format": "docx",
            "open": false,
            "language": "fr",
            "title": "Chapitre 3",
            "exercises": exercises()
        }),
    )
    .await;
    assert_eq!(result.outcome, ToolOutcome::Failed, "{result:?}");
    assert!(
        text(&result).contains("does not end in .docx"),
        "{result:?}"
    );
    session.stop().await;
}
