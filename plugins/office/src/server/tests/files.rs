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
                    "change": {
                        "kind": "replace",
                        "find": "monde",
                        "replace": "ciel",
                        "which": "all"
                    }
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
            json!({ "document": path, "change": { "kind": "insert", "text": "x" } }),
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
                Some(json!({ "path": path, "change": { "kind": "insert", "text": "x" } })),
            ),
            cancel,
        )
        .await
        .expect_err("the call is cancelled");
    assert_eq!(fs::read(&path).expect("the file reads"), before);
}

#[tokio::test]
async fn an_excel_file_is_changed_then_read_with_no_excel() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("Notes.xlsx");
    let mut workbook = rust_xlsxwriter::Workbook::new();
    workbook
        .add_worksheet()
        .set_name("Élèves")
        .expect("a sheet name")
        .write(0, 0, "Nom")
        .expect("a cell");
    workbook.save(&path).expect("the workbook is written");
    let call = async |tool: &'static str, arguments| {
        let response = server()
            .dispatch(request(tool, Some(arguments)), CancellationToken::new())
            .await
            .expect("the call answers");
        let result = complete(response);
        assert_eq!(result.is_error, Some(false), "{result:?}");
        text_of(&result).to_owned()
    };
    let written = call(
        "xlsx.write_file",
        json!({
            "path": path,
            "sheet": "Élèves",
            "cell": "B2",
            "content": { "type": "number", "value": "15,5" }
        }),
    )
    .await;
    assert!(
        written.contains("the number 15.5 to Élèves!B2"),
        "{written}"
    );
    let read = call(
        "xlsx.read_file",
        json!({ "path": path, "sheet": "Élèves", "range": "A1:C3" }),
    )
    .await;
    assert_eq!(
        read,
        "Sheet Élèves — A1:B2, 2 row(s), 2 column(s)\n  A1 = Nom\n  B2 = 15.5"
    );

    let formula = call(
        "xlsx.write_formula_file",
        json!({ "path": path, "sheet": "Élèves", "cell": "B3", "formula": "=B2*2" }),
    )
    .await;
    assert!(
        formula.contains("the formula \"=B2*2\" to Élèves!B3"),
        "{formula}"
    );

    let before = fs::read(&path).expect("the file reads");
    let refused = server()
        .dispatch(
            request(
                "xlsx.write_file",
                Some(json!({
                    "path": path,
                    "sheet": "Élèves",
                    "cell": "B4",
                    "content": { "type": "text", "value": "=B2*2" }
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("the refusal is a tool result");
    let result = complete(refused);
    assert_eq!(result.is_error, Some(true));
    assert!(
        text_of(&result).contains("xlsx.write_formula_file"),
        "{result:?}"
    );
    assert_eq!(fs::read(&path).expect("the file reads"), before);
}
