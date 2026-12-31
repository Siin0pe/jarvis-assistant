mod fakes;
mod files;
mod powerpoint;

use serde_json::json;

use jarvis_plugins::test_support::{complete, request, text_of};

use super::{CANCELLED, CancellationToken, OfficeServer, Work, run};
use crate::error::OfficeError;
use fakes::{Failure, FakeExcel, FakePowerPoint, FakeWord};

/// A server over the three fakes, with one document each.
fn server() -> OfficeServer {
    OfficeServer::new(
        FakeWord::new().0,
        FakePowerPoint::new().0,
        FakeExcel::new().0,
    )
}

#[tokio::test]
async fn office_list_open_lists_the_documents_of_every_application() {
    let server = server();
    let response = server
        .dispatch(request("office.list_open", None), CancellationToken::new())
        .await
        .expect("a listing answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let text = text_of(&result);
    assert!(text.contains("Word — Rapport.docx"), "{text}");
    assert!(text.contains("PowerPoint — Présentation.pptx"), "{text}");
    assert!(text.contains("Excel — Budget.xlsx"), "{text}");
}

#[tokio::test]
async fn a_listing_skips_an_application_that_is_not_running() {
    let server = OfficeServer::new(
        FakeWord::not_running(),
        FakePowerPoint::empty(),
        FakeExcel::new().0,
    );
    let response = server
        .dispatch(request("office.list_open", None), CancellationToken::new())
        .await
        .expect("a listing answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let text = text_of(&result);
    assert!(text.contains("Budget.xlsx"), "{text}");
    assert!(!text.contains("Word"), "{text}");
}

#[tokio::test]
async fn docx_read_returns_the_document_text() {
    let server = server();
    let response = server
        .dispatch(
            request("docx.read", Some(json!({ "document": "Rapport.docx" }))),
            CancellationToken::new(),
        )
        .await
        .expect("a read answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    assert_eq!(text_of(&result), "Bonjour");
}

#[tokio::test]
async fn docx_edit_dispatches_the_plan() {
    let (word, edited) = FakeWord::new();
    let server = OfficeServer::new(word, FakePowerPoint::empty(), FakeExcel::empty());
    let response = server
        .dispatch(
            request(
                "docx.edit",
                Some(json!({
                    "document": "Rapport.docx",
                    "action": "replace",
                    "find": "old",
                    "replace": "new"
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("an edit answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    assert_eq!(text_of(&result), "changed");
    assert_eq!(
        *edited.lock(),
        vec!["the window \"Rapport.docx\"".to_owned()]
    );
}

#[tokio::test]
async fn xlsx_read_returns_the_sheets() {
    let server = server();
    let response = server
        .dispatch(
            request(
                "xlsx.read",
                Some(json!({ "document": "Budget.xlsx", "sheet": "Feuille1" })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("a read answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let text = text_of(&result);
    assert!(text.contains("Feuille1"), "{text}");
    assert!(text.contains("A1:B2"), "{text}");
    assert!(text.contains("A1 = Poste"), "{text}");
    assert!(text.contains("B2 = 42"), "{text}");
}

#[tokio::test]
async fn xlsx_read_of_a_missing_sheet_is_a_tool_error() {
    let server = OfficeServer::new(
        FakeWord::empty(),
        FakePowerPoint::empty(),
        FakeExcel::failing(Failure::NoSheet),
    );
    let response = server
        .dispatch(
            request(
                "xlsx.read",
                Some(json!({ "document": "Budget.xlsx", "sheet": "Absente" })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("the refusal is a tool result");
    let result = complete(response);
    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("no sheet"), "{result:?}");
}

#[tokio::test]
async fn xlsx_write_and_write_formula_dispatch_a_value_and_a_formula() {
    let (excel, writes) = FakeExcel::new();
    let server = OfficeServer::new(FakeWord::empty(), FakePowerPoint::empty(), excel);
    server
        .dispatch(
            request(
                "xlsx.write",
                Some(json!({
                    "document": "Budget.xlsx",
                    "sheet": "Feuille1",
                    "cell": "B2",
                    "content": { "type": "number", "value": "12,5" }
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("a value answers");
    server
        .dispatch(
            request(
                "xlsx.write_formula",
                Some(json!({
                    "document": "Budget.xlsx",
                    "sheet": "Feuille1",
                    "cell": "B2",
                    "formula": "=SUM(A1:A3)"
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("a formula answers");
    let calls = writes.lock();
    assert!(calls[0].contains("Feuille1!B2"), "{calls:?}");
    assert!(calls[0].contains("Number(12.5)"), "{calls:?}");
    assert!(calls[1].contains("SUM(A1:A3)"), "{calls:?}");
}

#[tokio::test]
async fn xlsx_write_refuses_a_formula_field_and_a_leading_equals() {
    let (excel, writes) = FakeExcel::new();
    let server = OfficeServer::new(FakeWord::empty(), FakePowerPoint::empty(), excel);
    let error = server
        .dispatch(
            request(
                "xlsx.write",
                Some(json!({
                    "document": "Budget.xlsx",
                    "sheet": "Feuille1",
                    "cell": "B2",
                    "formula": "=1+1"
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect_err("formula is no longer a field of xlsx.write");
    assert!(error.message.contains("unknown field"), "{error:?}");

    let response = server
        .dispatch(
            request(
                "xlsx.write",
                Some(json!({
                    "document": "Budget.xlsx",
                    "sheet": "Feuille1",
                    "cell": "B2",
                    "content": { "type": "text", "value": "=1+1" }
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("the refusal is a tool result");
    let result = complete(response);
    assert_eq!(result.is_error, Some(true));
    assert!(
        text_of(&result).contains("xlsx.write_formula"),
        "{result:?}"
    );
    assert!(writes.lock().is_empty());
}

#[tokio::test]
async fn an_unknown_action_never_reaches_word() {
    let (word, edited) = FakeWord::new();
    let server = OfficeServer::new(word, FakePowerPoint::empty(), FakeExcel::empty());
    let error = server
        .dispatch(
            request(
                "docx.edit",
                Some(json!({
                    "document": "Rapport.docx",
                    "change": { "kind": "delete", "find": "old" }
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect_err("the action is refused");
    assert!(error.message.contains("unknown variant"), "{error:?}");
    assert!(edited.lock().is_empty());
}

#[tokio::test]
async fn an_unknown_tool_is_refused() {
    let server = server();
    let error = server
        .dispatch(request("xlsx.delete", None), CancellationToken::new())
        .await
        .expect_err("an unknown tool is refused");
    assert!(
        error.message.contains("unknown tool xlsx.delete"),
        "{error:?}"
    );
}

#[tokio::test]
async fn an_unknown_field_is_an_invalid_params_error() {
    let server = server();
    let error = server
        .dispatch(
            request(
                "pptx.read",
                Some(json!({ "document": "Présentation.pptx", "shape": 1 })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect_err("the field is refused");
    assert!(error.message.contains("unknown field"), "{error:?}");
}

#[tokio::test]
async fn a_word_refusal_is_a_tool_error() {
    let server = OfficeServer::new(
        FakeWord::failing("Word is busy"),
        FakePowerPoint::empty(),
        FakeExcel::empty(),
    );
    let response = server
        .dispatch(request("office.list_open", None), CancellationToken::new())
        .await
        .expect("the refusal is a tool result");
    let result = complete(response);
    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("Word is busy"), "{result:?}");
}

#[tokio::test]
async fn a_cancelled_call_touches_no_document() {
    let (powerpoint, edited) = FakePowerPoint::new();
    let server = OfficeServer::new(FakeWord::empty(), powerpoint, FakeExcel::empty());
    let cancel = CancellationToken::new();
    cancel.cancel();
    let error = server
        .dispatch(
            request(
                "pptx.edit",
                Some(json!({
                    "document": "Présentation.pptx",
                    "slide": 1,
                    "change": { "kind": "insert", "shape": 2, "text": "hello" }
                })),
            ),
            cancel,
        )
        .await
        .expect_err("the call is cancelled");
    assert!(error.message.contains(CANCELLED), "{error:?}");
    assert!(edited.lock().is_empty());
}

#[test]
fn run_refuses_a_cancelled_call_before_touching_word() {
    let (word, edited) = FakeWord::new();
    let server = OfficeServer::new(word, FakePowerPoint::empty(), FakeExcel::empty());
    let args = serde_json::from_value(json!({
        "document": "Rapport.docx",
        "change": { "kind": "replace", "find": "old", "replace": "new", "which": "all" }
    }))
    .expect("the edit arguments parse");
    let cancel = CancellationToken::new();
    cancel.cancel();
    let error = run(&server, Work::Edit(args), &cancel).expect_err("a cancelled call stops at run");
    assert!(matches!(error, OfficeError::Cancelled), "{error:?}");
    assert!(edited.lock().is_empty());
}

#[cfg(not(windows))]
#[tokio::test]
async fn the_tools_say_office_is_unavailable_here() {
    let server = OfficeServer::new(
        crate::word::SystemWord,
        crate::powerpoint::SystemPowerPoint,
        crate::excel::SystemExcel,
    );
    for (tool, arguments) in [
        ("office.list_open", None),
        (
            "pptx.read",
            Some(json!({ "document": "Présentation.pptx" })),
        ),
        ("xlsx.read", Some(json!({ "document": "Budget.xlsx" }))),
    ] {
        let response = server
            .dispatch(request(tool, arguments), CancellationToken::new())
            .await
            .expect("the refusal is a tool result");
        let result = complete(response);
        assert_eq!(result.is_error, Some(true), "{tool}");
        assert!(
            text_of(&result).contains("unavailable on this system"),
            "{tool}: {result:?}"
        );
    }
}

#[test]
fn the_tools_are_those_the_manifest_declares() {
    let tools = super::tools::tools();
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        [
            "office.list_open",
            "docx.read",
            "docx.edit",
            "docx.read_file",
            "docx.edit_file",
            "pptx.read",
            "pptx.edit",
            "xlsx.read",
            "xlsx.write",
            "xlsx.write_formula",
            "xlsx.read_file",
            "xlsx.write_file",
            "xlsx.write_formula_file",
            "pptx.read_file",
            "pptx.edit_file",
        ]
    );
    assert_eq!(tools[6].input_schema["additionalProperties"], json!(false));
    assert_eq!(
        tools[6].input_schema["properties"]["change"]["properties"]["shape"]["minimum"],
        json!(1)
    );
    for (index, target, field, forbidden) in [
        (8, "document", "content", "formula"),
        (9, "document", "formula", "content"),
        (11, "path", "content", "formula"),
        (12, "path", "formula", "content"),
    ] {
        let schema = &tools[index].input_schema;
        assert_eq!(schema["required"], json!([target, "sheet", "cell", field]));
        assert!(schema["properties"].get(forbidden).is_none());
        assert_eq!(schema["additionalProperties"], json!(false));
    }
    assert_eq!(
        tools[5].input_schema["properties"]["slide"]["minimum"],
        json!(1)
    );
    // A file is named by its `path`, never by a window name: the manifest
    // declares `/path`, so the gate canonicalizes and checks it.
    for tool in [&tools[3], &tools[4]] {
        assert_eq!(tool.input_schema["required"][0], json!("path"));
        assert_eq!(tool.input_schema["additionalProperties"], json!(false));
        assert!(tool.input_schema["properties"].get("document").is_none());
    }
}
