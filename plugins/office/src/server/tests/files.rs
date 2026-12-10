//! The tools for a `.docx` file that is not open, on a real temporary file.

use std::fs;

use serde_json::json;
use tokio_util::sync::CancellationToken;

use super::{complete, request, server, text_of};
use jarvis_ooxml::fixture;

const BODY: &str = r"<w:p><w:r><w:t>Bonjour le monde</w:t></w:r></w:p>";

#[tokio::test]
async fn docx_read_file_returns_the_text_of_the_file() {
    let dir = tempfile::tempdir().expect("a folder");
    let path =
        fixture::write(dir.path(), &fixture::document(BODY)).expect("the fixture is written");
    let response = server()
        .dispatch(
            request("docx.read_file", Some(json!({ "path": path }))),
            CancellationToken::new(),
        )
        .await
        .expect("a read answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    assert_eq!(text_of(&result), "Bonjour le monde");
}

#[tokio::test]
async fn docx_edit_file_writes_a_tracked_change_into_the_file() {
    let dir = tempfile::tempdir().expect("a folder");
    let path =
        fixture::write(dir.path(), &fixture::document(BODY)).expect("the fixture is written");
    let response = server()
        .dispatch(
            request(
                "docx.edit_file",
                Some(json!({
                    "path": path,
                    "action": "replace",
                    "find": "monde",
                    "replace": "ciel"
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("an edit answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let part =
        String::from_utf8(fixture::part(&path, "word/document.xml").expect("the fixture is read"))
            .expect("UTF-8");
    assert!(part.contains("<w:del "), "{part}");
    assert!(part.contains("<w:delText"), "{part}");
    assert!(part.contains("<w:ins "), "{part}");
    assert!(part.contains("ciel"), "{part}");
}

#[tokio::test]
async fn a_file_tool_takes_a_path_and_no_window_name() {
    let dir = tempfile::tempdir().expect("a folder");
    let path =
        fixture::write(dir.path(), &fixture::document(BODY)).expect("the fixture is written");
    let before = fs::read(&path).expect("the file reads");
    for (tool, arguments) in [
        ("docx.read_file", json!({ "document": path })),
        (
            "docx.edit_file",
            json!({ "document": path, "action": "insert", "text": "x" }),
        ),
        // Both at once: the unknown field is the refusal.
        (
            "docx.read_file",
            json!({ "path": path, "document": "a.docx" }),
        ),
    ] {
        let error = server()
            .dispatch(request(tool, Some(arguments)), CancellationToken::new())
            .await
            .expect_err("the arguments are refused");
        assert!(error.message.contains("document") || error.message.contains("path"));
    }
    assert_eq!(fs::read(&path).expect("the file reads"), before);
}

#[tokio::test]
async fn a_file_that_is_not_there_or_not_a_docx_is_a_refusal_not_a_crash() {
    let dir = tempfile::tempdir().expect("a folder");
    let missing = dir.path().join("none.docx");
    let text = dir.path().join("notes.txt");
    fs::write(&text, "not a package").expect("the file is written");
    for path in [missing, text] {
        let response = server()
            .dispatch(
                request("docx.read_file", Some(json!({ "path": path }))),
                CancellationToken::new(),
            )
            .await
            .expect("the refusal is a tool result");
        let result = complete(response);
        assert_eq!(result.is_error, Some(true), "{path:?}");
    }
}

#[tokio::test]
async fn a_cancelled_file_edit_writes_nothing() {
    let dir = tempfile::tempdir().expect("a folder");
    let path =
        fixture::write(dir.path(), &fixture::document(BODY)).expect("the fixture is written");
    let before = fs::read(&path).expect("the file reads");
    let cancel = CancellationToken::new();
    cancel.cancel();
    server()
        .dispatch(
            request(
                "docx.edit_file",
                Some(json!({ "path": path, "action": "insert", "text": "x" })),
            ),
            cancel,
        )
        .await
        .expect_err("the call is cancelled");
    assert_eq!(fs::read(&path).expect("the file reads"), before);
}
