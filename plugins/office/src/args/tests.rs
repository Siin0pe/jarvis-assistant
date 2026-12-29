use rmcp::handler::server::tool::parse_json_object;
use serde_json::{Map, Value, json};

use super::{
    CellContent, CellValue, DocumentArgs, Edit, EditArgs, EmptyArgs, Format, PptxEditArgs,
    PptxReadArgs, PresentationEdit, XlsxFileWriteArgs, XlsxFileWriteFormulaArgs, XlsxReadArgs,
    XlsxWriteArgs, XlsxWriteFormulaArgs,
};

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
fn an_unknown_action_is_refused() {
    let result = parse_json_object::<EditArgs>(args(json!({
        "document": "a.docx",
        "action": "delete",
        "find": "x"
    })));
    assert!(result.is_err());
    let result = parse_json_object::<PptxEditArgs>(args(json!({
        "document": "a.pptx",
        "action": "delete",
        "slide": 1
    })));
    assert!(result.is_err());
}

#[test]
fn a_replacement_needs_both_texts_but_may_replace_with_nothing() {
    let missing_find = parse_json_object::<EditArgs>(args(json!({
        "document": "a.docx",
        "action": "replace",
        "replace": "new"
    })))
    .expect("the shape is right")
    .plan();
    assert!(missing_find.is_err());

    let missing_replace = parse_json_object::<EditArgs>(args(json!({
        "document": "a.docx",
        "action": "replace",
        "find": "old"
    })))
    .expect("the shape is right")
    .plan();
    assert!(missing_replace.is_err());

    let deleted = parse_json_object::<EditArgs>(args(json!({
        "document": "a.docx",
        "action": "replace",
        "find": "old",
        "replace": ""
    })))
    .expect("the shape is right")
    .plan()
    .expect("an empty replacement deletes the text");
    assert_eq!(
        deleted,
        Edit::Replace {
            find: "old".to_owned(),
            replace: String::new(),
        }
    );
}

#[test]
fn an_insert_needs_text() {
    let result = parse_json_object::<EditArgs>(args(json!({
        "document": "a.docx",
        "action": "insert"
    })))
    .expect("the shape is right")
    .plan();
    assert!(result.is_err());
}

#[test]
fn a_format_needs_a_text_and_something_to_change() {
    let no_format = parse_json_object::<EditArgs>(args(json!({
        "document": "a.docx",
        "action": "format",
        "find": "old"
    })))
    .expect("the shape is right")
    .plan();
    assert!(no_format.is_err());

    let empty_format = parse_json_object::<EditArgs>(args(json!({
        "document": "a.docx",
        "action": "format",
        "find": "old",
        "format": {}
    })))
    .expect("the shape is right")
    .plan();
    assert!(empty_format.is_err());

    let bold = parse_json_object::<EditArgs>(args(json!({
        "document": "a.docx",
        "action": "format",
        "find": "old",
        "format": { "bold": true }
    })))
    .expect("the shape is right")
    .plan()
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

#[test]
fn a_pptx_replacement_needs_a_find_and_may_replace_with_nothing() {
    let missing_find = parse_json_object::<PptxEditArgs>(args(json!({
        "document": "a.pptx",
        "action": "replace",
        "slide": 1,
        "replace": "new"
    })))
    .expect("the shape is right")
    .plan();
    assert!(missing_find.is_err());

    let deleted = parse_json_object::<PptxEditArgs>(args(json!({
        "document": "a.pptx",
        "action": "replace",
        "slide": 1,
        "find": "old",
        "replace": ""
    })))
    .expect("the shape is right")
    .plan()
    .expect("an empty replacement deletes the text");
    assert_eq!(
        deleted,
        PresentationEdit::Replace {
            slide: 1,
            find: "old".to_owned(),
            replace: String::new(),
        }
    );
}

#[test]
fn a_pptx_insert_needs_text_and_a_shape() {
    let no_shape = parse_json_object::<PptxEditArgs>(args(json!({
        "document": "a.pptx",
        "action": "insert",
        "slide": 1,
        "text": "hello"
    })))
    .expect("the shape is right")
    .plan();
    assert!(no_shape.is_err());

    let no_text = parse_json_object::<PptxEditArgs>(args(json!({
        "document": "a.pptx",
        "action": "insert",
        "slide": 1,
        "shape": 2
    })))
    .expect("the shape is right")
    .plan();
    assert!(no_text.is_err());

    let insert = parse_json_object::<PptxEditArgs>(args(json!({
        "document": "a.pptx",
        "action": "insert",
        "slide": 1,
        "shape": 2,
        "text": "hello"
    })))
    .expect("the shape is right")
    .plan()
    .expect("a shape and a text are enough");
    assert_eq!(
        insert,
        PresentationEdit::Insert {
            slide: 1,
            shape: 2,
            text: "hello".to_owned(),
        }
    );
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
        "value": "1",
        "formula": "=1+1"
    })));
    assert!(both.is_err());

    for raw in ["=SUM(A1:A3)", " =1+1", "="] {
        let open = parse_json_object::<XlsxWriteArgs>(args(json!({
            "document": "a.xlsx",
            "sheet": "Feuille1",
            "cell": "A1",
            "value": raw
        })))
        .expect("the shape is right")
        .plan();
        assert!(open.is_err(), "{raw:?}");

        let file = parse_json_object::<XlsxFileWriteArgs>(args(json!({
            "path": "/tmp/a.xlsx",
            "sheet": "Feuille1",
            "cell": "A1",
            "value": raw
        })))
        .expect("the shape is right")
        .plan();
        assert!(file.is_err(), "{raw:?}");
    }

    let (_, value) = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1",
        "value": "42"
    })))
    .expect("the shape is right")
    .plan()
    .expect("a value is enough");
    assert_eq!(value.content, CellContent::Value(CellValue::Number(42.0)));

    for text in ["0612", "+33"] {
        let (_, written) = parse_json_object::<XlsxWriteArgs>(args(json!({
            "document": "a.xlsx",
            "sheet": "Feuille1",
            "cell": "A1",
            "value": text
        })))
        .expect("the shape is right")
        .plan()
        .expect("stays text");
        assert_eq!(
            written.content,
            CellContent::Value(CellValue::Text(text.to_owned()))
        );
    }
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
        "value": "42"
    })));
    assert!(value_field.is_err());

    let bad_cell = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A0",
        "value": "1"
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
            "value": bad
        })))
        .expect("the shape is right")
        .plan();
        assert!(in_value.is_err(), "value {bad:?}");

        let in_sheet = parse_json_object::<XlsxWriteArgs>(args(json!({
            "document": "a.xlsx",
            "sheet": bad,
            "cell": "A1",
            "value": "ok"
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
            "value": emoji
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
