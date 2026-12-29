use jarvis_protocol::connection::sheets;
use jarvis_protocol::{AlwaysOffer, Decision, PermissionReason};
use serde_json::json;

use super::{
    CONNECTION_OWNER_PREFIX, HashMap, Lang, PlannedCall, ToolCall, ToolCallId, Value, invalid_call,
    parse, word,
};
use crate::permissions::test_support;

fn call(tool: &str, arguments: Value) -> ToolCall {
    let owner = format!("{CONNECTION_OWNER_PREFIX}sheets-1");
    ToolCall {
        arguments,
        decision: Some(Decision::Ask),
        ..test_support::call(&owner, tool)
    }
}

fn worded(tool: &str, arguments: Value, lang: Lang) -> (String, Option<String>) {
    let mut calls = [PlannedCall {
        call: call(tool, arguments),
        summary: tool.to_owned(),
        read_only: false,
        reason: Some(PermissionReason::OnlineService),
        needs_validation: true,
        value: Some("raw".to_owned()),
        folder: None,
        always: AlwaysOffer::Tool,
        connection: None,
    }];
    let mut said = ["Utiliser un outil".to_owned()];
    let objects = HashMap::from([(ToolCallId::new("c1"), "Dépenses".to_owned())]);
    word(&mut calls, &mut said, &objects, lang);
    let ([planned], [said]) = (calls, said);
    assert_eq!(planned.summary, said);
    assert!(!said.contains("raw-id"));
    (said, planned.value)
}

#[test]
fn an_added_row_shows_the_spreadsheet_the_range_and_every_value() {
    let (said, value) = worded(
        "append_values",
        json!({
            "spreadsheetId": "raw-id",
            "range": "Feuille1!A1",
            "values": [["2026-03-01", "Café", 12, true]],
        }),
        Lang::Fr,
    );
    assert_eq!(said, "Ajouter une ligne à « Dépenses » (plage Feuille1!A1)");
    assert_eq!(value.as_deref(), Some("2026-03-01 | Café | 12 | true"));
}

#[test]
fn every_row_is_shown_whole_on_its_own_line() {
    let (said, value) = worded(
        "append_values",
        json!({
            "spreadsheetId": "raw-id",
            "range": "A1",
            "values": [["Café", 2.5], ["Thé\nvert", "a, b"]],
        }),
        Lang::Fr,
    );
    assert_eq!(said, "Ajouter 2 lignes à « Dépenses » (plage A1)");
    assert_eq!(value.as_deref(), Some("Café | 2.5\nThé⏎vert | a, b"));
}

#[test]
fn written_cells_formulas_and_cleared_ranges_have_their_own_sentence() {
    let (said, value) = worded(
        "update_values",
        json!({ "spreadsheetId": "raw-id", "range": "B2:C2", "values": [["a", "b"]] }),
        Lang::Fr,
    );
    assert_eq!(said, "Écrire des cellules de « Dépenses » (plage B2:C2)");
    assert_eq!(value.as_deref(), Some("a | b"));

    let (said, value) = worded(
        "update_formulas",
        json!({ "spreadsheetId": "raw-id", "range": "C1", "formulas": [["=SUM(A1:B1)"]] }),
        Lang::Fr,
    );
    assert_eq!(said, "Écrire une formule dans « Dépenses » (plage C1)");
    assert_eq!(value.as_deref(), Some("=SUM(A1:B1)"));

    let (said, value) = worded(
        "update_formulas",
        json!({ "spreadsheetId": "raw-id", "range": "C1:E1", "formulas": [["=A1", "", null]] }),
        Lang::En,
    );
    assert_eq!(said, "Write formulas in “Dépenses” (range C1:E1)");
    assert_eq!(value.as_deref(), Some("=A1 | (empty) | (unchanged)"));

    let (said, value) = worded(
        "batch_clear_values",
        json!({ "spreadsheetId": "raw-id", "ranges": ["A2:C2", "E1"] }),
        Lang::Fr,
    );
    assert_eq!(
        said,
        "Vider des cellules de « Dépenses » (plages A2:C2, E1)"
    );
    assert_eq!(value, None);
}

#[test]
fn the_simple_writes_refuse_an_empty_value_and_a_formula() {
    for tool in ["append_values", "update_values"] {
        let refusal = |value: Value| {
            invalid_call(&call(
                tool,
                json!({ "spreadsheetId": "s", "range": "A1", "values": [["ok", value]] }),
            ))
        };
        for empty in [
            json!(""),
            json!("  "),
            json!(null),
            json!("'"),
            json!("\u{200d}"),
        ] {
            let reason = refusal(empty.clone()).expect("refused");
            assert!(reason.contains("batch_clear_values"), "{tool} {empty}");
        }
        for formula in [
            "=1+1",
            " =IMPORTDATA(\"https://example.com\")",
            "+IMPORTDATA(\"https://example.com\")",
            "-SUM(A1)",
            "+A1",
            "-B2*100",
            "+'Feuille 2'!A1",
            "+total",
        ] {
            let reason = refusal(json!(formula)).expect("refused");
            assert!(reason.contains("update_formulas"), "{tool} {formula}");
        }
        for text in [
            json!("-12"),
            json!("+33 (0)6 12 34 56 78"),
            json!("-20 %"),
            json!("👩\u{200d}💻 ❤\u{fe0f}"),
            json!("+33 6 12 34 56 78"),
            json!(0),
            json!(false),
        ] {
            assert_eq!(refusal(text), None);
        }
    }
}

#[test]
fn one_cell_never_looks_like_two_cells_or_two_rows() {
    let (_, value) = worded(
        "update_values",
        json!({ "range": "A1", "values": [["Loyer | 900", "a   b"]] }),
        Lang::Fr,
    );
    assert_eq!(value.as_deref(), Some("Loyer \\| 900 | a ␣␣b"));
}

#[test]
fn a_text_that_reorders_the_line_is_refused() {
    for (tool, arguments) in [
        (
            "update_formulas",
            json!({ "range": "A1", "formulas": [["=A1\u{202e}"]] }),
        ),
        (
            "update_values",
            json!({ "range": "A1", "values": [["a\u{2066}b"]] }),
        ),
        ("batch_clear_values", json!({ "ranges": ["A1\u{202e}"] })),
        (
            "update_values",
            json!({ "range": "A1", "values": [["Courses\u{200b}"]] }),
        ),
        (
            "append_values",
            json!({ "range": "A1", "values": [["Courses\u{e0041}"]] }),
        ),
    ] {
        assert!(invalid_call(&call(tool, arguments)).is_some(), "{tool}");
    }
}

#[test]
fn what_the_card_cannot_show_is_refused() {
    for (tool, arguments) in [
        (
            "update_values",
            json!({ "range": "A1", "values": [[["nested"]]] }),
        ),
        (
            "update_values",
            json!({ "range": "A1", "values": [[{ "a": 1 }]] }),
        ),
        ("update_values", json!({ "range": "A1", "values": "a,b" })),
        ("update_values", json!({ "range": "A1", "values": [] })),
        ("update_values", json!({ "range": "A1", "values": [[]] })),
        ("update_values", json!({ "values": [["a"]] })),
        (
            "update_values",
            json!({ "range": "A1", "values": [["a"]], "valueInputOption": "RAW" }),
        ),
        (
            "update_formulas",
            json!({ "range": "A1", "formulas": [[["=1"]]] }),
        ),
        (
            "update_formulas",
            json!({ "range": "A1", "formulas": [["=A1", "(inchangée)"]] }),
        ),
        ("batch_clear_values", json!({ "ranges": [] })),
        ("batch_clear_values", json!({ "ranges": "A1" })),
        ("batch_clear_values", json!({ "ranges": [1] })),
    ] {
        assert!(
            invalid_call(&call(tool, arguments.clone())).is_some(),
            "{tool} {arguments}"
        );
    }
}

#[test]
fn every_tool_that_changes_a_spreadsheet_has_its_card() {
    for tool in sheets::CHANGES {
        assert!(parse(&call(tool, json!({}))).is_some(), "{tool}");
    }
}

#[test]
fn a_tool_whose_spreadsheet_was_not_named_is_left_as_it_was() {
    let mut calls = [PlannedCall {
        call: call("update_values", json!({ "range": "A1", "values": [["a"]] })),
        summary: "update_values".to_owned(),
        read_only: false,
        reason: Some(PermissionReason::OnlineService),
        needs_validation: true,
        value: None,
        folder: None,
        always: AlwaysOffer::Tool,
        connection: None,
    }];
    let mut said = ["Utiliser un outil".to_owned()];
    word(&mut calls, &mut said, &HashMap::new(), Lang::Fr);
    assert_eq!(said, ["Utiliser un outil"]);
}
