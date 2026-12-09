//! The study server as the core starts it: a real child process over stdio.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

#[path = "support/fixtures.rs"]
mod fixtures;

use std::time::Duration;

use jarvis_plugins::StdioLauncher;
use jarvis_protocol::{
    McpLauncher, McpServerSpec, McpSession, PluginId, ToolCall, ToolCallId, ToolContent,
    ToolOutcome, ToolResult, TurnId,
};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

/// Long enough for a loaded runner, far below the test's 30 s limit.
const WAIT: Duration = Duration::from_secs(10);

async fn start() -> Box<dyn McpSession> {
    let (sender, _notices) = mpsc::channel(8);
    let server = McpServerSpec {
        name: "study".to_owned(),
        command: env!("CARGO_BIN_EXE_jarvis-study").to_owned(),
        args: Vec::new(),
        env: Vec::new(),
    };
    timeout(
        WAIT,
        StdioLauncher.start(&PluginId::new("jarvis.study"), &server, sender),
    )
    .await
    .expect("the start took too long")
    .expect("the study server starts")
}

fn call(tool: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new(format!("call-{tool}")),
        plugin_id: PluginId::new("jarvis.study"),
        tool: tool.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

async fn run(session: &dyn McpSession, tool: &str, arguments: Value) -> ToolResult {
    timeout(
        WAIT,
        session.call(
            &TurnId::new("t-33"),
            &call(tool, arguments),
            CancellationToken::new(),
        ),
    )
    .await
    .expect("the call took too long")
}

fn text(result: &ToolResult) -> &str {
    match result.content.first() {
        Some(ToolContent::Text { text }) => text,
        other => panic!("no text in {other:?}"),
    }
}

#[tokio::test]
async fn a_docx_course_reads_page_by_page_and_the_sheet_is_written() {
    let dir = tempfile::tempdir().expect("a folder");
    let docx = fixtures::write_docx(dir.path())
        .to_string_lossy()
        .into_owned();
    let session = start().await;
    let names: Vec<&str> = session
        .tools()
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(names, ["study.read_course", "study.write_sheet"]);

    let read = run(
        session.as_ref(),
        "study.read_course",
        json!({ "path": docx }),
    )
    .await;
    assert_eq!(read.outcome, ToolOutcome::Done, "{read:?}");
    let body = text(&read);
    assert!(body.contains("(Word, 3 pages)"), "{body}");
    assert!(body.contains("[Page 1]\nPremière page\nSuite"), "{body}");
    assert!(body.contains("[Page 2]\nDeuxième page"), "{body}");
    assert!(body.contains("[Page 3]\nTroisième page"), "{body}");

    let sheet = dir.path().join("fiche.docx").to_string_lossy().into_owned();
    let write = run(
        session.as_ref(),
        "study.write_sheet",
        json!({
            "path": sheet,
            "title": "Fiche de révision",
            "content": "# Notions\n- Une notion\n\nSources : page 1."
        }),
    )
    .await;
    assert_eq!(write.outcome, ToolOutcome::Done, "{write:?}");
    assert!(
        text(&write).contains("Wrote the revision sheet"),
        "{write:?}"
    );
    let written = jarvis_ooxml::docx::read(&sheet).expect("the sheet reads");
    assert!(written.contains("Fiche de révision"), "{written}");
    assert!(written.contains("Notions"), "{written}");
    assert!(written.contains("Une notion"), "{written}");
    assert!(written.contains("Sources : page 1."), "{written}");
    session.stop().await;
}

#[tokio::test]
async fn a_pdf_and_a_presentation_are_read_with_their_pages() {
    let dir = tempfile::tempdir().expect("a folder");
    let pdf = fixtures::write_pdf(dir.path())
        .to_string_lossy()
        .into_owned();
    let pptx = fixtures::write_pptx(dir.path())
        .to_string_lossy()
        .into_owned();
    let session = start().await;

    let read = run(
        session.as_ref(),
        "study.read_course",
        json!({ "path": pdf }),
    )
    .await;
    assert_eq!(read.outcome, ToolOutcome::Done, "{read:?}");
    let body = text(&read);
    assert!(body.contains("(PDF, 2 pages)"), "{body}");
    assert!(body.contains("[Page 1]"), "{body}");
    assert!(body.contains("First page"), "{body}");
    assert!(body.contains("[Page 2]"), "{body}");
    assert!(body.contains("Second page"), "{body}");

    let read = run(
        session.as_ref(),
        "study.read_course",
        json!({ "path": pptx }),
    )
    .await;
    assert_eq!(read.outcome, ToolOutcome::Done, "{read:?}");
    let body = text(&read);
    assert!(body.contains("(PowerPoint, 2 slides)"), "{body}");
    assert!(body.contains("[Slide 1]\nDeuxième diapositive"), "{body}");
    assert!(body.contains("[Slide 2]\nPremière diapositive"), "{body}");
    session.stop().await;
}

#[tokio::test]
async fn a_file_that_is_not_a_course_is_refused() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("notes.txt");
    std::fs::write(&path, "not a course").expect("the file is written");
    let session = start().await;
    let result = run(
        session.as_ref(),
        "study.read_course",
        json!({ "path": path.to_string_lossy().into_owned() }),
    )
    .await;
    assert_eq!(result.outcome, ToolOutcome::Failed, "{result:?}");
    assert!(text(&result).contains("not a course file"), "{result:?}");
    session.stop().await;
}
