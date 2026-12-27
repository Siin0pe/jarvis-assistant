use rmcp::handler::server::tool::parse_json_object;
use serde_json::{Map, Value, json};

use super::{
    CellContent, CellValue, DocumentArgs, Edit, EditArgs, EmptyArgs, Format, PptxEditArgs,
    PptxReadArgs, PresentationEdit, XlsxReadArgs, XlsxWriteArgs,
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
fn an_xlsx_write_takes_a_value_or_a_formula_but_not_both() {
    let neither = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1"
    })))
    .expect("the shape is right")
    .plan();
    assert!(neither.is_err());

    let both = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1",
        "value": "1",
        "formula": "=1+1"
    })))
    .expect("the shape is right")
    .plan();
    assert!(both.is_err());

    let value = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1",
        "value": "42"
    })))
    .expect("the shape is right")
    .plan()
    .expect("a value is enough");
    assert_eq!(value.content, CellContent::Value(CellValue::Number(42.0)));

    let formula = parse_json_object::<XlsxWriteArgs>(args(json!({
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
}

#[test]
fn an_xlsx_write_refuses_a_cell_outside_the_grid_and_a_bare_equals() {
    let bad_cell = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A0",
        "value": "1"
    })))
    .expect("the shape is right")
    .plan();
    assert!(bad_cell.is_err());

    let bare = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1",
        "formula": "="
    })))
    .expect("the shape is right")
    .plan();
    assert!(bare.is_err());

    let not_a_formula = parse_json_object::<XlsxWriteArgs>(args(json!({
        "document": "a.xlsx",
        "sheet": "Feuille1",
        "cell": "A1",
        "formula": "SUM(A1:A3)"
    })))
    .expect("the shape is right")
    .plan();
    assert!(not_a_formula.is_err());
}
