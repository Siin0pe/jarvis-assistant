//! The exercises writer through the MCP server: two Word documents, the
//! exercises and their separate correction.

#[path = "support/session.rs"]
mod session;

use jarvis_protocol::ToolOutcome;
use serde_json::json;

use session::{run, start, text};

#[tokio::test]
async fn the_exercises_and_their_correction_are_written_as_two_documents() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir
        .path()
        .join("exercices.docx")
        .to_string_lossy()
        .into_owned();
    let session = start().await;
    let result = run(
        session.as_ref(),
        "study.write_exercises",
        json!({
            "path": path,
            "title": "Chapitre 3",
            "exercises": "# Questions\n- Que vaut 2 + 2 ?\n- Citez la loi de Newton.\n\nSources : page 1.",
            "answers": "# Réponses\n- 4\n- La loi de l'action et de la réaction.\n\nSources : page 1."
        }),
    )
    .await;
    assert_eq!(result.outcome, ToolOutcome::Done, "{result:?}");
    assert!(
        text(&result).contains("and their correction to"),
        "{result:?}"
    );
    assert_eq!(
        jarvis_ooxml::docx::read(&path).expect("the exercises read"),
        "Chapitre 3\nQuestions\n• Que vaut 2 + 2 ?\n• Citez la loi de Newton.\nSources : page 1."
    );
    let correction = dir.path().join("exercices-corrige.docx");
    assert_eq!(
        jarvis_ooxml::docx::read(correction.to_str().expect("the correction's path is UTF-8"))
            .expect("the correction reads"),
        "Corrigé — Chapitre 3\nRéponses\n• 4\n• La loi de l'action et de la réaction.\nSources : page 1."
    );
    session.stop().await;
}

#[tokio::test]
async fn an_empty_correction_writes_neither_document() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir
        .path()
        .join("exercices.docx")
        .to_string_lossy()
        .into_owned();
    let session = start().await;
    let result = run(
        session.as_ref(),
        "study.write_exercises",
        json!({
            "path": path,
            "title": "Chapitre 3",
            "exercises": "- Une question",
            "answers": "  \n"
        }),
    )
    .await;
    assert_eq!(result.outcome, ToolOutcome::Failed, "{result:?}");
    assert!(
        text(&result).contains("the correction is empty"),
        "{result:?}"
    );
    assert!(!std::path::Path::new(&path).exists());
    assert!(!dir.path().join("exercices-corrige.docx").exists());
    session.stop().await;
}

#[tokio::test]
async fn a_path_that_is_not_a_docx_is_refused() {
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
            "title": "Chapitre 3",
            "exercises": "- Une question",
            "answers": "- Une réponse"
        }),
    )
    .await;
    assert_eq!(result.outcome, ToolOutcome::Failed, "{result:?}");
    assert!(text(&result).contains("not a .docx file"), "{result:?}");
    session.stop().await;
}
