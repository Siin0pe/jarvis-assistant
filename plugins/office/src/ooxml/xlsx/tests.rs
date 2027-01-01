//! A change to one cell of a workbook that holds what a spreadsheet library
//! loses when it writes a file again.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use jarvis_ooxml::fixture;
use rust_xlsxwriter::{
    Chart, ChartType, ConditionalFormatDataBar, ConditionalFormatIconSet,
    ConditionalFormatIconType, DataValidation, ExcelDateTime, Format, Formula, Note, Sparkline,
    Table, Workbook,
};
use tokio_util::sync::CancellationToken;

use super::{read, write};
use crate::error::OfficeError;
use crate::excel::{CellContent, CellValue, CellWrite, check_cell, check_range};

/// A budget: amounts with a format and visual rules, their total, a chart, a
/// table, a note, a list, a merge and a date.
fn budget(dir: &Path) -> PathBuf {
    let path = dir.join("Budget été.xlsx");
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("Budget & co").unwrap();
    let euros = Format::new().set_bold().set_num_format("# ##0.00 €");
    for row in 0..5_u32 {
        sheet.write(row, 0, format!("Poste {row}")).unwrap();
        sheet
            .write_with_format(row, 1, f64::from(row) * 10.0, &euros)
            .unwrap();
    }
    sheet
        .write_formula(5, 1, Formula::new("=SUM(B1:B5)").set_result("100"))
        .unwrap();
    sheet
        .add_conditional_format(0, 1, 4, 1, &ConditionalFormatDataBar::new())
        .unwrap();
    let icons =
        ConditionalFormatIconSet::new().set_icon_type(ConditionalFormatIconType::ThreeArrows);
    sheet.add_conditional_format(0, 1, 4, 1, &icons).unwrap();
    let list = DataValidation::new()
        .allow_list_strings(&["oui", "non"])
        .unwrap();
    sheet.add_data_validation(0, 2, 4, 2, &list).unwrap();
    let mut chart = Chart::new(ChartType::Doughnut);
    chart.add_series().set_values(("Budget & co", 0, 1, 4, 1));
    sheet.insert_chart(7, 5, &chart).unwrap();
    sheet.insert_note(0, 0, &Note::new("une note")).unwrap();
    sheet.add_table(9, 0, 12, 1, &Table::new()).unwrap();
    let line = Sparkline::new().set_range(("Budget & co", 0, 1, 4, 1));
    sheet.add_sparkline(0, 4, &line).unwrap();
    sheet
        .merge_range(14, 0, 14, 2, "fusion", &Format::new())
        .unwrap();
    let day = Format::new().set_num_format("dd/mm/yyyy");
    let date = ExcelDateTime::from_ymd(2026, 12, 25).unwrap();
    sheet.write_with_format(15, 0, &date, &day).unwrap();
    workbook.add_worksheet().set_name("Vide").unwrap();
    workbook.save(&path).unwrap();
    path
}

fn parts(path: &Path) -> BTreeMap<String, Vec<u8>> {
    fixture::names(path)
        .unwrap()
        .into_iter()
        .map(|name| {
            let bytes = fixture::part(path, &name).unwrap();
            (name, bytes)
        })
        .collect()
}

fn text(value: &str) -> CellContent {
    CellContent::Value(CellValue::Text(value.to_owned()))
}

fn number(value: f64) -> CellContent {
    CellContent::Value(CellValue::Number(value))
}

fn put(path: &Path, cell: &str, content: CellContent) -> Result<String, OfficeError> {
    write(
        path.to_str().unwrap(),
        &CellWrite {
            // Excel compares sheet names without case.
            sheet: "budget & CO".to_owned(),
            cell: check_cell(cell).unwrap(),
            content,
        },
        &CancellationToken::new(),
    )
}

fn cell(path: &Path, address: &str) -> Option<String> {
    let range = check_range(address).unwrap();
    let sheets = read(path.to_str().unwrap(), Some("Budget & co"), Some(range)).unwrap();
    let mut cells = sheets.into_iter().next()?.cells?;
    cells.pop().map(|cell| cell.text)
}

#[test]
fn a_changed_cell_leaves_every_other_part_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let path = budget(dir.path());
    let before = parts(&path);
    put(&path, "B2", number(42.5)).unwrap();
    let after = parts(&path);
    assert_eq!(
        before.keys().collect::<Vec<_>>(),
        after.keys().collect::<Vec<_>>()
    );
    let changed: Vec<&str> = before
        .iter()
        .filter(|(name, bytes)| after.get(*name) != Some(bytes))
        .map(|(name, _)| name.as_str())
        .collect();
    assert!(
        changed
            .iter()
            .all(|name| ["xl/workbook.xml", "xl/worksheets/sheet1.xml"].contains(name)),
        "{changed:?}"
    );
    // In the sheet itself, the cell alone changes.
    let sheet = |parts: &BTreeMap<String, Vec<u8>>| {
        String::from_utf8(parts["xl/worksheets/sheet1.xml"].clone()).unwrap()
    };
    let old = sheet(&before);
    let start = old.find(r#"<c r="B2""#).unwrap();
    let end = start + old[start..].find("</c>").unwrap() + 4;
    // And the total, which depended on it, loses its result.
    let expected = format!(
        r#"{}<c r="B2" s="1"><v>42.5</v></c>{}"#,
        &old[..start],
        old[end..].replace("<f>SUM(B1:B5)</f><v>100</v>", "<f>SUM(B1:B5)</f>")
    );
    assert!(!expected.contains("<v>100</v>"));
    // The writer spells an apostrophe or a quote of a text another way.
    let expected = jarvis_ooxml::xml::parse(expected.as_bytes()).unwrap();
    let after = jarvis_ooxml::xml::parse(sheet(&after).as_bytes()).unwrap();
    assert_eq!(after, expected);
}

#[test]
fn a_value_written_is_read_back_in_an_old_cell_and_in_new_ones() {
    let dir = tempfile::tempdir().unwrap();
    let path = budget(dir.path());
    for (address, content, expected) in [
        ("B2", number(-0.5), "-0.5"),
        (
            "B3",
            text("  a < b & « c »\nligne 2 "),
            "  a < b & « c »\nligne 2 ",
        ),
        // Before every cell of its row, after them, in a gap, past the end.
        ("D1", text("nouveau"), "nouveau"),
        ("A6", text("Total"), "Total"),
        ("C8", number(7.0), "7"),
        ("AB100", number(1e21), "1000000000000000000000"),
    ] {
        put(&path, address, content).unwrap();
        assert_eq!(cell(&path, address).as_deref(), Some(expected), "{address}");
    }
    assert_eq!(cell(&path, "A2").as_deref(), Some("Poste 1"));
    let summary = read(path.to_str().unwrap(), None, None).unwrap();
    assert_eq!(summary[0].used_range, "A1:AB100");
}

#[test]
fn an_old_total_is_never_read_as_the_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = budget(dir.path());
    let answer = put(&path, "B2", number(1000.0)).unwrap();
    assert!(
        answer.ends_with("are not computed again until a spreadsheet opens it."),
        "{answer}"
    );
    assert_eq!(
        cell(&path, "B6").as_deref(),
        Some("=SUM(B1:B5) (not computed yet)")
    );
    let formula = CellContent::Formula("=IF(B1<B2,\"oui\",\"non\")".to_owned());
    put(&path, "D2", formula).unwrap();
    assert_eq!(
        cell(&path, "D2").as_deref(),
        Some("=IF(B1<B2,\"oui\",\"non\") (not computed yet)")
    );
}

#[test]
fn a_workbook_computed_by_excel_gives_its_results_and_its_dates() {
    let dir = tempfile::tempdir().unwrap();
    let path = budget(dir.path());
    assert_eq!(cell(&path, "A16").as_deref(), Some("2026-12-25"));
    // As Excel saves it: nothing left to compute.
    let workbook = String::from_utf8(fixture::part(&path, "xl/workbook.xml").unwrap()).unwrap();
    let saved = workbook.replace(r#" fullCalcOnLoad="1""#, "");
    jarvis_ooxml::Package::new(path.clone())
        .replace_part("xl/workbook.xml", saved.as_bytes())
        .unwrap();
    assert_eq!(cell(&path, "B6").as_deref(), Some("100"));
}

#[test]
fn a_change_that_would_break_the_workbook_is_refused_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = budget(dir.path());
    let before = std::fs::read(&path).unwrap();
    for (address, why) in [
        ("B10", "header of a table"),
        ("B15", "merged cells A15:C15"),
    ] {
        let error = put(&path, address, number(1.0)).unwrap_err().to_string();
        assert!(error.contains(why), "{address}: {error}");
    }
    let long = put(&path, "A1", text(&"a".repeat(32_768))).unwrap_err();
    assert!(long.to_string().contains("32767"), "{long}");
    assert!(put(&path, "A1", text("a\u{1}")).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    // The top left cell of a merge, and the body of a table, are free.
    put(&path, "A15", text("titre")).unwrap();
    put(&path, "B11", number(3.0)).unwrap();
}

#[test]
fn a_protected_sheet_and_shared_or_array_formulas_are_refused() {
    let sheet = |extra: &str| {
        let source = format!(
            r#"<worksheet><sheetData><row r="1"><c r="A1"><f t="shared" ref="A1:A3" si="0">B1</f><v>1</v></c><c r="C1"><f t="array" ref="C1:C3">D1:D3</f><v>1</v></c></row><row><c r="A2"><f t="shared" si="0"/><v>1</v></c></row></sheetData>{extra}</worksheet>"#
        );
        jarvis_ooxml::xml::parse(source.as_bytes()).unwrap()
    };
    let refused = |extra: &str, address: &str| {
        let sheet = sheet(extra);
        super::cell::check(sheet.root().unwrap(), check_cell(address).unwrap()).is_err()
    };
    assert!(refused("", "A1"));
    // A copy of the shared formula may change alone.
    assert!(!refused("", "A2"));
    for address in ["C1", "C2", "C3"] {
        assert!(refused("", address), "{address}");
    }
    assert!(!refused("", "C4"));
    assert!(refused(r#"<sheetProtection sheet="1"/>"#, "Z9"));
}

#[test]
fn a_new_cell_takes_the_look_of_its_row_or_its_column() {
    let source = br#"<worksheet><cols><col min="2" max="4" style="7"/></cols><sheetData><row r="1" s="9" customFormat="1" spans="1:1"/><row r="3"/></sheetData></worksheet>"#;
    let mut sheet = jarvis_ooxml::xml::parse(source).unwrap();
    let root = sheet.root_mut().unwrap();
    for address in ["C1", "C2", "E3"] {
        super::cell::set(root, check_cell(address).unwrap(), &number(1.0)).unwrap();
    }
    let written = String::from_utf8(sheet.to_bytes().unwrap()).unwrap();
    for expected in [
        r#"<row r="1" s="9" customFormat="1"><c r="C1" s="9">"#,
        r#"<row r="2"><c r="C2" s="7">"#,
        r#"<row r="3"><c r="E3"><v>1</v></c></row>"#,
    ] {
        assert!(written.contains(expected), "{written}");
    }
}

/// `LibreOffice` shows the results a file holds, old ones included.
#[test]
fn the_old_results_of_every_sheet_leave_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = budget(dir.path());
    let other = r#"<worksheet><sheetData><row r="1"><c r="A1" t="str"><f>'Budget &amp; co'!A1</f><v>vieux</v></c><c r="B1"><f t="array" ref="B1:B2">SORT(D1:D2)</f><v>8</v></c><c r="D1"><v>5</v></c></row><row r="2"><c r="B2"><v>9</v></c></row></sheetData></worksheet>"#;
    jarvis_ooxml::Package::new(path.clone())
        .replace_part("xl/worksheets/sheet2.xml", other.as_bytes())
        .unwrap();
    put(&path, "A1", text("neuf")).unwrap();
    let after =
        String::from_utf8(fixture::part(&path, "xl/worksheets/sheet2.xml").unwrap()).unwrap();
    for old in ["vieux", "<v>8</v>", "<v>9</v>", "t=\"str\""] {
        assert!(!after.contains(old), "{old}: {after}");
    }
    // What the user typed stays, and so do the formulas.
    assert!(after.contains("<v>5</v>"), "{after}");
    assert!(after.contains("SORT(D1:D2)"), "{after}");
}

/// Excel calls a workbook damaged when its chain names a cell with no formula.
#[test]
fn the_calculation_chain_goes_with_every_mention_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = budget(dir.path());
    let mut all = parts(&path);
    let mention = |all: &mut BTreeMap<String, Vec<u8>>, part: &str, end: &str, added: &str| {
        let source = String::from_utf8(all[part].clone()).unwrap();
        all.insert(
            part.to_owned(),
            source.replace(end, &format!("{added}{end}")).into_bytes(),
        );
    };
    mention(
        &mut all,
        "[Content_Types].xml",
        "</Types>",
        r#"<Override PartName="/xl/calcChain.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.calcChain+xml"/>"#,
    );
    mention(
        &mut all,
        "xl/_rels/workbook.xml.rels",
        "</Relationships>",
        r#"<Relationship Id="rId99" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/calcChain" Target="calcChain.xml"/>"#,
    );
    all.insert(
        "xl/calcChain.xml".to_owned(),
        br#"<calcChain><c r="B6" i="1"/></calcChain>"#.to_vec(),
    );
    let listed: Vec<(&str, &[u8])> = all
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();
    jarvis_ooxml::Package::new(path.clone())
        .write(&listed)
        .unwrap();
    put(&path, "B6", number(5.0)).unwrap();
    let after = parts(&path);
    assert!(!after.contains_key("xl/calcChain.xml"));
    for (name, bytes) in &after {
        let source = String::from_utf8_lossy(bytes);
        assert!(!source.contains("calcChain"), "{name}: {source}");
    }
    assert_eq!(cell(&path, "B6").as_deref(), Some("5"));
}

#[test]
fn a_missing_sheet_another_file_and_a_cancelled_call_change_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = budget(dir.path());
    let before = std::fs::read(&path).unwrap();
    let mut change = CellWrite {
        sheet: "Absente".to_owned(),
        cell: check_cell("A1").unwrap(),
        content: number(1.0),
    };
    let name = path.to_str().unwrap();
    let live = CancellationToken::new();
    assert!(matches!(
        write(name, &change, &live),
        Err(OfficeError::NoSheet(_))
    ));
    "Budget & co".clone_into(&mut change.sheet);
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert!(matches!(
        write(name, &change, &cancelled),
        Err(OfficeError::Cancelled)
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let other = dir.path().join("notes.txt");
    std::fs::write(&other, "x").unwrap();
    assert!(read(other.to_str().unwrap(), None, None).is_err());
    let fake = dir.path().join("faux.xlsx");
    std::fs::write(&fake, "x").unwrap();
    assert!(read(fake.to_str().unwrap(), None, None).is_err());
}
