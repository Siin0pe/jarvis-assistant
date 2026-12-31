use rmcp::handler::server::tool::parse_json_object;
use serde_json::{Map, Value, json};

use super::{
    CellContent, CellValue, DocumentArgs, Edit, EditArgs, EmptyArgs, Occurrences, OfficeError,
    PptxEditArgs, PptxReadArgs, PresentationEdit, XlsxFileWriteArgs, XlsxFileWriteFormulaArgs,
    XlsxReadArgs, XlsxWriteArgs, XlsxWriteFormulaArgs,
};
use crate::format::Format;

fn args(value: Value) -> Map<String, Value> {
    serde_json::from_value(value).expect("an object")
}

#[test]
fn an_unknown_field_is_refused() {
    let result =
        parse_json_object::<DocumentArgs>(args(json!({ "document": "a.docx", "range": 1 })));
    assert!(result.is_err());
    let result = parse_json_object::<EmptyArgs>(args(json!({ "document": "a.docx" })));
    assert!(result.is_err());
    let result = parse_json_object::<PptxReadArgs>(args(json!({
        "document": "a.pptx",
        "shape": 1
    })));
    assert!(result.is_err());
    let result = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1",
        "number": 1
    })));
    assert!(result.is_err());
}

#[test]
fn a_read_needs_a_document() {
    assert!(parse_json_object::<DocumentArgs>(args(json!({}))).is_err());
}

#[test]
fn an_unknown_change_is_refused() {
    let result = parse_json_object::<EditArgs>(args(json!({
        "document": "a.docx",
        "change": { "kind": "delete", "find": "x" }
    })));
    assert!(result.is_err());
    let result = parse_json_object::<PptxEditArgs>(args(json!({
        "document": "a.pptx",
        "slide": 1,
        "change": { "kind": "delete" }
    })));
    assert!(result.is_err());
}

/// The refusal of a change that lacks `field`, as the model reads it.
fn word_refusal(change: &Value) -> String {
    parse_json_object::<EditArgs>(args(json!({ "document": "a.docx", "change": change })))
        .expect_err("a field is missing")
        .message
        .into_owned()
}

#[test]
fn a_word_change_missing_a_field_is_refused_naming_it() {
    for (change, field) in [
        (
            json!({ "kind": "replace", "replace": "b", "which": "all" }),
            "find",
        ),
        (
            json!({ "kind": "replace", "find": "a", "which": "all" }),
            "replace",
        ),
        (
            json!({ "kind": "replace", "find": "a", "replace": "b" }),
            "which",
        ),
        (json!({ "kind": "insert" }), "text"),
        (
            json!({ "kind": "format", "format": { "bold": true } }),
            "find",
        ),
        (json!({ "kind": "format", "find": "a" }), "format"),
    ] {
        let message = word_refusal(&change);
        assert!(
            message.contains(&format!("missing field `{field}`")),
            "{change}: {message}"
        );
    }
}

#[test]
fn a_field_of_another_change_is_refused() {
    let message = word_refusal(&json!({ "kind": "insert", "text": "a", "find": "b" }));
    assert!(message.contains("unknown field `find`"), "{message}");
}

fn word_plan(change: &Value) -> Result<Edit, OfficeError> {
    parse_json_object::<EditArgs>(args(json!({ "document": "a.docx", "change": change })))
        .expect("the shape is right")
        .plan()
}

#[test]
fn a_replacement_says_which_occurrences_and_may_replace_with_nothing() {
    for (which, expected) in [("all", Occurrences::All), ("first", Occurrences::First)] {
        let edit =
            word_plan(&json!({ "kind": "replace", "find": "old", "replace": "", "which": which }))
                .expect("an empty replacement deletes the text");
        assert_eq!(
            edit,
            Edit::Replace {
                find: "old".to_owned(),
                replace: String::new(),
                which: expected,
            }
        );
    }
}

#[test]
fn an_empty_text_or_format_is_refused() {
    for change in [
        json!({ "kind": "replace", "find": "", "replace": "b", "which": "all" }),
        json!({ "kind": "insert", "text": "" }),
        json!({ "kind": "format", "find": "", "format": { "bold": true } }),
        json!({ "kind": "format", "find": "old", "format": {} }),
    ] {
        assert!(word_plan(&change).is_err(), "{change}");
    }
    let bold = word_plan(&json!({ "kind": "format", "find": "old", "format": { "bold": true } }))
        .expect("a known field is enough");
    assert_eq!(
        bold,
        Edit::Format {
            find: "old".to_owned(),
            format: Format {
                bold: Some(true),
                ..Format::default()
            },
        }
    );
}

#[test]
fn a_pptx_read_takes_a_positive_slide() {
    let every = parse_json_object::<PptxReadArgs>(args(json!({ "document": "a.pptx" })))
        .expect("the shape is right");
    assert_eq!(every.slide().expect("no slide is fine"), None);

    let one = parse_json_object::<PptxReadArgs>(args(json!({
        "document": "a.pptx",
        "slide": 2
    })))
    .expect("the shape is right");
    assert_eq!(one.slide().expect("a slide is fine"), Some(2));

    let zero = parse_json_object::<PptxReadArgs>(args(json!({
        "document": "a.pptx",
        "slide": 0
    })))
    .expect("the shape is right");
    assert!(zero.slide().is_err());
}

fn pptx_plan(change: &Value) -> Result<PresentationEdit, String> {
    parse_json_object::<PptxEditArgs>(args(json!({
        "document": "a.pptx",
        "slide": 1,
        "change": change
    })))
    .map_err(|error| error.message.into_owned())?
    .plan()
    .map_err(|error| error.to_string())
}

#[test]
fn a_pptx_change_missing_a_field_is_refused_naming_it() {
    for (change, field) in [
        (
            json!({ "kind": "replace", "replace": "b", "which": "all" }),
            "find",
        ),
        (
            json!({ "kind": "replace", "find": "a", "replace": "b" }),
            "which",
        ),
        (json!({ "kind": "insert", "text": "hello" }), "shape"),
        (json!({ "kind": "insert", "shape": 2 }), "text"),
    ] {
        let message = pptx_plan(&change).expect_err("a field is missing");
        assert!(
            message.contains(&format!("missing field `{field}`")),
            "{change}: {message}"
        );
    }
}

#[test]
fn a_pptx_change_keeps_what_it_says() {
    assert_eq!(
        pptx_plan(&json!({ "kind": "replace", "find": "old", "replace": "", "which": "first" })),
        Ok(PresentationEdit::Replace {
            slide: 1,
            find: "old".to_owned(),
            replace: String::new(),
            which: Occurrences::First,
        })
    );
    assert_eq!(
        pptx_plan(&json!({ "kind": "insert", "shape": 2, "text": "hello" })),
        Ok(PresentationEdit::Insert {
            slide: 1,
            shape: 2,
            text: "hello".to_owned(),
        })
    );
    assert!(pptx_plan(&json!({ "kind": "insert", "shape": 0, "text": "hello" })).is_err());
}

#[test]
fn an_xlsx_read_needs_a_sheet_for_a_range() {
    let (sheet, range) = parse_json_object::<XlsxReadArgs>(args(json!({ "document": "a.xlsx" })))
        .expect("the shape is right")
        .check()
        .expect("no sheet or range is fine");
    assert_eq!(sheet, None);
    assert_eq!(range, None);

    let no_sheet = parse_json_object::<XlsxReadArgs>(args(json!({
        "document": "a.xlsx",
        "range": "A1:B2"
    })))
    .expect("the shape is right")
    .check();
    assert!(no_sheet.is_err());

    let bad_range = parse_json_object::<XlsxReadArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "range": "A0:B2"
    })))
    .expect("the shape is right")
    .check();
    assert!(bad_range.is_err());

    let (sheet, range) = parse_json_object::<XlsxReadArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "range": "A1:B2"
    })))
    .expect("the shape is right")
    .check()
    .expect("a sheet with a range is fine");
    assert_eq!(sheet.as_deref(), Some("Feuille1"));
    assert_eq!(
        range.map(|range| range.to_string()).as_deref(),
        Some("A1:B2")
    );
}

#[test]
fn an_xlsx_write_takes_only_a_value_and_refuses_formulas() {
    let missing = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1"
    })));
    assert!(missing.is_err());

    let no_type = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1",
        "content": { "value": "1" }
    })))
    .expect_err("the type is required");
    assert!(
        no_type.message.contains("missing field `type`"),
        "{no_type:?}"
    );

    let formula_field = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1",
        "formula": "=1+1"
    })));
    assert!(formula_field.is_err());

    let both = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1",
        "content": { "type": "text", "value": "1" },
        "formula": "=1+1"
    })));
    assert!(both.is_err());

    for raw in ["=SUM(A1:A3)", " =1+1", "="] {
        let open = parse_json_object::<XlsxWriteArgs>(args(json!({
            "document": "a.xlsx",
            "sheet": "Feuille1",
            "cell": "A1",
            "content": { "type": "text", "value": raw }
        })))
        .expect("the shape is right")
        .plan();
        assert!(open.is_err(), "{raw:?}");

        let file = parse_json_object::<XlsxFileWriteArgs>(args(json!({
            "path": "/tmp/a.xlsx",
            "sheet": "Feuille1",
            "cell": "A1",
            "content": { "type": "text", "value": raw }
        })))
        .expect("the shape is right")
        .plan();
        assert!(file.is_err(), "{raw:?}");
    }

    for (kind, text, expected) in [
        ("number", "12,5", CellValue::Number(12.5)),
        ("number", "42", CellValue::Number(42.0)),
        ("text", "42", CellValue::Text("42".to_owned())),
        ("text", "007", CellValue::Text("007".to_owned())),
        (
            "text",
            "06 12 34 56 78",
            CellValue::Text("06 12 34 56 78".to_owned()),
        ),
        (
            "text",
            "+33612345678",
            CellValue::Text("+33612345678".to_owned()),
        ),
    ] {
        let (_, written) = parse_json_object::<XlsxWriteArgs>(args(json!({
            "document": "a.xlsx",
            "sheet": "Feuille1",
            "cell": "A1",
            "content": { "type": kind, "value": text }
        })))
        .expect("the shape is right")
        .plan()
        .expect("the value is of its type");
        assert_eq!(
            written.content,
            CellContent::Value(expected),
            "{kind} {text}"
        );
    }

    let long = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1",
        "content": { "type": "number", "value": "1234567890123456" }
    })))
    .expect("the shape is right")
    .plan()
    .expect_err("16 digits are refused");
    assert!(long.to_string().contains("15 digits"), "{long}");
}

#[test]
fn an_xlsx_formula_write_requires_a_formula_starting_with_equals() {
    let (_, formula) = parse_json_object::<XlsxWriteFormulaArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "B2",
        "formula": "=SUM(A1:A3)"
    })))
    .expect("the shape is right")
    .plan()
    .expect("a formula is enough");
    assert_eq!(
        formula.content,
        CellContent::Formula("=SUM(A1:A3)".to_owned())
    );

    let (_, file_formula) = parse_json_object::<XlsxFileWriteFormulaArgs>(args(json!({
        "path": "/tmp/a.xlsx",
        "sheet": "Feuille1",
        "cell": "B2",
        "formula": "=SUM(A1:A3)"
    })))
    .expect("the shape is right")
    .plan()
    .expect("a file formula is enough");
    assert_eq!(
        file_formula.content,
        CellContent::Formula("=SUM(A1:A3)".to_owned())
    );

    let value_field = parse_json_object::<XlsxWriteFormulaArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "B2",
        "content": { "type": "number", "value": "42" }
    })));
    assert!(value_field.is_err());

    let bad_cell = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A0",
        "content": { "type": "number", "value": "1" }
    })))
    .expect("the shape is right")
    .plan();
    assert!(bad_cell.is_err());

    for bad in ["=", "=  ", "SUM(A1:A3)"] {
        let result = parse_json_object::<XlsxWriteFormulaArgs>(args(json!({
            "document": "a.xlsx",
            "sheet": "Feuille1",
            "cell": "A1",
            "formula": bad
        })))
        .expect("the shape is right")
        .plan();
        assert!(result.is_err(), "{bad:?}");
    }
}

#[test]
fn xlsx_writes_refuse_hidden_reordering_and_control_characters_but_keep_emoji() {
    for bad in [
        "ligne 1\nligne 2",
        "a\rb",
        "a\tb",
        "a\0b",
        "a\u{2028}b",
        "a\u{2029}b",
        "a\u{202e}b",
        "a\u{200b}b",
    ] {
        let in_value = parse_json_object::<XlsxWriteArgs>(args(json!({
            "document": "a.xlsx",
            "sheet": "Feuille1",
            "cell": "A1",
            "content": { "type": "text", "value": bad }
        })))
        .expect("the shape is right")
        .plan();
        assert!(in_value.is_err(), "value {bad:?}");

        let in_sheet = parse_json_object::<XlsxWriteArgs>(args(json!({
            "document": "a.xlsx",
            "sheet": bad,
            "cell": "A1",
            "content": { "type": "text", "value": "ok" }
        })))
        .expect("the shape is right")
        .plan();
        assert!(in_sheet.is_err(), "sheet {bad:?}");

        let in_formula = parse_json_object::<XlsxWriteFormulaArgs>(args(json!({
            "document": "a.xlsx",
            "sheet": "Feuille1",
            "cell": "A1",
            "formula": format!("=SUM({bad})")
        })))
        .expect("the shape is right")
        .plan();
        assert!(in_formula.is_err(), "formula {bad:?}");
    }

    for emoji in ["☀️", "👨‍👩‍👧"] {
        let (_, written) = parse_json_object::<XlsxWriteArgs>(args(json!({
            "document": "a.xlsx",
            "sheet": "Feuille1",
            "cell": "A1",
            "content": { "type": "text", "value": emoji }
        })))
        .expect("the shape is right")
        .plan()
        .expect("emoji joiners and variation selectors pass");
        assert_eq!(
            written.content,
            CellContent::Value(CellValue::Text(emoji.to_owned()))
        );
    }
}

#[test]
fn a_content_or_a_change_given_as_an_array_is_refused() {
    let content = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1",
        "content": ["text", "hidden from the card"]
    })));
    assert!(content.is_err());

    let change = parse_json_object::<EditArgs>(args(json!({
        "document": "a.docx",
        "change": ["insert", "x"]
    })));
    assert!(change.is_err());
}
