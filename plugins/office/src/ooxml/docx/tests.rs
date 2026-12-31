//! The closed-document path, on small packages the tests build themselves.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use super::{Format, OfficeError, WORD_PART, edit_at, read};
use crate::edit::{Edit, Occurrences};
use jarvis_ooxml::fixture;

const DATE: &str = "2026-12-09T05:35:00Z";

fn text_of(path: &Path) -> &str {
    path.to_str().expect("the fixture path is UTF-8")
}

fn replace(find: &str, replace: &str) -> Edit {
    Edit::Replace {
        find: find.to_owned(),
        replace: replace.to_owned(),
        which: Occurrences::All,
    }
}

fn bold() -> Format {
    Format {
        bold: Some(true),
        ..Format::default()
    }
}

#[test]
fn a_closed_document_reads_its_visible_text() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = concat!(
        r"<w:p><w:r><w:t>Bonjour</w:t></w:r></w:p>",
        r"<w:p><w:del><w:r><w:delText>ancien</w:delText></w:r></w:del>",
        r"<w:ins><w:r><w:t>nouveau</w:t></w:r></w:ins></w:p>",
        r"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>cellule</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"
    );
    let path =
        fixture::write(dir.path(), &fixture::document(body)).expect("the fixture is written");
    assert_eq!(
        read(text_of(&path)).expect("the document reads"),
        "Bonjour\nnouveau\ncellule"
    );
}

#[test]
fn a_first_replacement_changes_the_first_occurrence_only() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = concat!(
        r"<w:p><w:r><w:t>un un</w:t></w:r></w:p>",
        r"<w:p><w:r><w:t>un</w:t></w:r></w:p>"
    );
    let path =
        fixture::write(dir.path(), &fixture::document(body)).expect("the fixture is written");
    let report = edit_at(
        text_of(&path),
        &Edit::Replace {
            find: "un".to_owned(),
            replace: "deux".to_owned(),
            which: Occurrences::First,
        },
        &CancellationToken::new(),
        DATE.to_owned(),
    )
    .expect("the edit applies");
    assert_eq!(report, "Replaced the first occurrence of \"un\".");
    assert_eq!(
        read(text_of(&path)).expect("the document reads"),
        "deux un\nun"
    );
}

#[test]
fn a_replacement_is_a_tracked_change_in_the_original_formatting() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = r"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Bonjour le monde</w:t></w:r></w:p>";
    let path =
        fixture::write(dir.path(), &fixture::document(body)).expect("the fixture is written");
    let report = edit_at(
        text_of(&path),
        &replace("le", "un"),
        &CancellationToken::new(),
        DATE.to_owned(),
    )
    .expect("the edit applies");
    assert_eq!(report, "Replaced every occurrence of \"le\".");
    assert_eq!(
        read(text_of(&path)).expect("the document reads"),
        "Bonjour un monde"
    );
    let xml = String::from_utf8(fixture::part(&path, WORD_PART).expect("the fixture is read"))
        .expect("the part is UTF-8");
    assert!(
        xml.contains(r#"<w:del w:id="1" w:author="Jarvis" w:date="2026-12-09T05:35:00Z">"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<w:delText xml:space="preserve">le</w:delText>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<w:ins w:id="2" w:author="Jarvis" w:date="2026-12-09T05:35:00Z">"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<w:t xml:space="preserve">un</w:t>"#),
        "{xml}"
    );
    // The two kept pieces and the deleted and inserted runs all keep the
    // paragraph's bold.
    assert_eq!(xml.matches("<w:b/>").count(), 4, "{xml}");
}

#[test]
fn a_replacement_splits_a_run_and_keeps_each_piece_of_formatting() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = r"<w:p><w:r><w:t>Bonjour le monde</w:t></w:r></w:p>";
    let path =
        fixture::write(dir.path(), &fixture::document(body)).expect("the fixture is written");
    edit_at(
        text_of(&path),
        &replace("jour", "X"),
        &CancellationToken::new(),
        DATE.to_owned(),
    )
    .expect("the edit applies");
    assert_eq!(
        read(text_of(&path)).expect("the document reads"),
        "BonX le monde"
    );
    let xml = String::from_utf8(fixture::part(&path, WORD_PART).expect("the fixture is read"))
        .expect("the part is UTF-8");
    assert!(
        xml.contains(r#"<w:t xml:space="preserve">Bon</w:t>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<w:t xml:space="preserve"> le monde</w:t>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<w:delText xml:space="preserve">jour</w:delText>"#),
        "{xml}"
    );
}

#[test]
fn a_replacement_spanning_two_runs_deletes_each_with_its_own_formatting() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = concat!(
        r"<w:p><w:r><w:rPr><w:i/></w:rPr><w:t>Bon</w:t></w:r>",
        r"<w:r><w:rPr><w:b/></w:rPr><w:t>jour</w:t></w:r></w:p>"
    );
    let path =
        fixture::write(dir.path(), &fixture::document(body)).expect("the fixture is written");
    edit_at(
        text_of(&path),
        &replace("Bonjour", "Salut"),
        &CancellationToken::new(),
        DATE.to_owned(),
    )
    .expect("the edit applies");
    assert_eq!(read(text_of(&path)).expect("the document reads"), "Salut");
    let xml = String::from_utf8(fixture::part(&path, WORD_PART).expect("the fixture is read"))
        .expect("the part is UTF-8");
    assert!(
        xml.contains(r#"<w:rPr><w:i/></w:rPr><w:delText xml:space="preserve">Bon</w:delText>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<w:rPr><w:b/></w:rPr><w:delText xml:space="preserve">jour</w:delText>"#),
        "{xml}"
    );
    // The insertion takes the formatting of the run the phrase starts in.
    assert!(
        xml.contains(r#"<w:rPr><w:i/></w:rPr><w:t xml:space="preserve">Salut</w:t>"#),
        "{xml}"
    );
}

#[test]
fn a_text_that_is_not_found_is_refused_and_the_file_is_unchanged() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = fixture::write(
        dir.path(),
        &fixture::document(r"<w:p><w:r><w:t>Bonjour</w:t></w:r></w:p>"),
    )
    .expect("the fixture is written");
    let before = std::fs::read(&path).expect("the fixture reads");
    let error = edit_at(
        text_of(&path),
        &replace("absent", "new"),
        &CancellationToken::new(),
        DATE.to_owned(),
    )
    .expect_err("the text is not there");
    assert!(
        matches!(&error, OfficeError::NotFound(text) if text == "absent"),
        "{error:?}"
    );
    assert_eq!(std::fs::read(&path).expect("the fixture reads"), before);
}

#[test]
fn an_insert_adds_a_tracked_paragraph_before_the_section_properties() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = concat!(
        r"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Début</w:t></w:r></w:p>",
        "<w:sectPr/>"
    );
    let path =
        fixture::write(dir.path(), &fixture::document(body)).expect("the fixture is written");
    edit_at(
        text_of(&path),
        &Edit::Insert {
            text: "Fin".to_owned(),
        },
        &CancellationToken::new(),
        DATE.to_owned(),
    )
    .expect("the edit applies");
    assert_eq!(
        read(text_of(&path)).expect("the document reads"),
        "Début\nFin"
    );
    let xml = String::from_utf8(fixture::part(&path, WORD_PART).expect("the fixture is read"))
        .expect("the part is UTF-8");
    assert!(
        xml.contains(
            r#"<w:ins w:id="1" w:author="Jarvis" w:date="2026-12-09T05:35:00Z"><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Fin</w:t>"#
        ),
        "{xml}"
    );
    let inserted = xml.find(">Fin<").expect("the inserted text is there");
    let section = xml
        .find("<w:sectPr/>")
        .expect("the section properties are there");
    assert!(inserted < section, "{xml}");
}

#[test]
fn a_format_is_tracked_and_keeps_the_previous_properties() {
    let dir = tempfile::tempdir().expect("a folder");
    let paragraph = r"<w:p><w:r><w:rPr><w:i/></w:rPr><w:t>old</w:t></w:r></w:p>";
    let path = fixture::write(
        dir.path(),
        &fixture::document(&format!("{paragraph}{paragraph}")),
    )
    .expect("the fixture is written");
    let report = edit_at(
        text_of(&path),
        &Edit::Format {
            find: "old".to_owned(),
            format: bold(),
        },
        &CancellationToken::new(),
        DATE.to_owned(),
    )
    .expect("the edit applies");
    assert_eq!(report, "Formatted 2 occurrence(s) of \"old\".");
    assert_eq!(
        read(text_of(&path)).expect("the document reads"),
        "old\nold"
    );
    let xml = String::from_utf8(fixture::part(&path, WORD_PART).expect("the fixture is read"))
        .expect("the part is UTF-8");
    assert_eq!(xml.matches("<w:rPrChange").count(), 2, "{xml}");
    assert!(
        xml.contains(r#"<w:b w:val="true"/><w:i/><w:rPrChange"#),
        "{xml}"
    );
    assert!(
        xml.contains(
            r#"<w:rPrChange w:id="1" w:author="Jarvis" w:date="2026-12-09T05:35:00Z"><w:rPr><w:i/></w:rPr></w:rPrChange>"#
        ),
        "{xml}"
    );
}

#[test]
fn the_other_parts_of_the_package_are_kept() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = fixture::write(
        dir.path(),
        &fixture::document(r"<w:p><w:r><w:t>Bonjour</w:t></w:r></w:p>"),
    )
    .expect("the fixture is written");
    let before = fixture::part(&path, "[Content_Types].xml").expect("the fixture is read");
    edit_at(
        text_of(&path),
        &replace("Bonjour", "Salut"),
        &CancellationToken::new(),
        DATE.to_owned(),
    )
    .expect("the edit applies");
    assert_eq!(
        fixture::part(&path, "[Content_Types].xml").expect("the fixture is read"),
        before
    );
}

#[test]
fn a_cancelled_edit_writes_nothing() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = fixture::write(
        dir.path(),
        &fixture::document(r"<w:p><w:r><w:t>Bonjour</w:t></w:r></w:p>"),
    )
    .expect("the fixture is written");
    let before = std::fs::read(&path).expect("the fixture reads");
    let cancel = CancellationToken::new();
    cancel.cancel();
    let error = edit_at(
        text_of(&path),
        &replace("Bonjour", "Salut"),
        &cancel,
        DATE.to_owned(),
    )
    .expect_err("the call is cancelled");
    assert!(matches!(&error, OfficeError::Cancelled), "{error:?}");
    assert_eq!(std::fs::read(&path).expect("the fixture reads"), before);
}

#[test]
fn a_file_that_is_not_a_docx_is_refused() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("notes.txt");
    std::fs::write(&path, "not a document").expect("the file is written");
    let error = read(text_of(&path)).expect_err("the extension is refused");
    assert!(
        matches!(&error, OfficeError::Invalid(message) if message.contains(".docx")),
        "{error:?}"
    );
}

#[test]
fn a_written_document_keeps_its_exact_bytes() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = concat!(
        r"<w:p><w:r><w:rPr><w:i/></w:rPr><w:lastRenderedPageBreak/><w:t>Bonjour le monde</w:t></w:r></w:p>",
        "<w:sectPr/>"
    );
    let path =
        fixture::write(dir.path(), &fixture::document(body)).expect("the fixture is written");
    let format = Format {
        bold: Some(true),
        font: Some("Calibri".to_owned()),
        ..Format::default()
    };
    for change in [
        replace("le", "un"),
        Edit::Format {
            find: "monde".to_owned(),
            format,
        },
        Edit::Insert {
            text: "Fin".to_owned(),
        },
    ] {
        edit_at(
            text_of(&path),
            &change,
            &CancellationToken::new(),
            DATE.to_owned(),
        )
        .expect("the edit applies");
    }
    let xml = String::from_utf8(fixture::part(&path, WORD_PART).expect("the fixture is read"))
        .expect("the part is UTF-8");
    let expected = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:body><w:p><w:r><w:rPr><w:i/></w:rPr><w:t xml:space="preserve">Bonjour </w:t></w:r>"#,
        r#"<w:del w:id="1" w:author="Jarvis" w:date="2026-12-09T05:35:00Z"><w:r><w:rPr><w:i/></w:rPr><w:delText xml:space="preserve">le</w:delText></w:r></w:del>"#,
        r#"<w:ins w:id="2" w:author="Jarvis" w:date="2026-12-09T05:35:00Z"><w:r><w:rPr><w:i/></w:rPr><w:t xml:space="preserve">un</w:t></w:r></w:ins>"#,
        r#"<w:r><w:rPr><w:i/></w:rPr><w:t xml:space="preserve"> </w:t></w:r>"#,
        r#"<w:r><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/><w:b w:val="true"/><w:i/>"#,
        r#"<w:rPrChange w:id="3" w:author="Jarvis" w:date="2026-12-09T05:35:00Z"><w:rPr><w:i/></w:rPr></w:rPrChange>"#,
        r#"</w:rPr><w:t xml:space="preserve">monde</w:t></w:r></w:p>"#,
        r#"<w:p><w:ins w:id="4" w:author="Jarvis" w:date="2026-12-09T05:35:00Z"><w:r>"#,
        r#"<w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/><w:b w:val="true"/><w:i/></w:rPr>"#,
        r#"<w:t xml:space="preserve">Fin</w:t></w:r></w:ins></w:p>"#,
        r#"<w:sectPr/></w:body></w:document>"#,
    );
    assert_eq!(xml, expected);
}

#[test]
fn a_file_that_is_not_a_package_is_refused() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("broken.docx");
    std::fs::write(&path, "not a zip archive").expect("the file is written");
    let error = read(text_of(&path)).expect_err("the package is refused");
    assert!(matches!(&error, OfficeError::Document { .. }), "{error:?}");
}

#[test]
fn a_first_replacement_changes_both_drawings_of_a_text_box() {
    let dir = tempfile::tempdir().expect("a folder");
    let drawing = r"<w:txbxContent><w:p><w:r><w:t>un</w:t></w:r></w:p></w:txbxContent>";
    let body = format!(
        r#"<w:p><w:r><mc:AlternateContent xmlns:mc="mc"><mc:Choice>{drawing}</mc:Choice><mc:Fallback>{drawing}</mc:Fallback></mc:AlternateContent></w:r></w:p>"#
    );
    let path =
        fixture::write(dir.path(), &fixture::document(&body)).expect("the fixture is written");
    edit_at(
        text_of(&path),
        &Edit::Replace {
            find: "un".to_owned(),
            replace: "deux".to_owned(),
            which: Occurrences::First,
        },
        &CancellationToken::new(),
        DATE.to_owned(),
    )
    .expect("the edit applies");
    let part = String::from_utf8(fixture::part(&path, WORD_PART).expect("the fixture is read"))
        .expect("UTF-8");
    assert_eq!(part.matches(">deux<").count(), 2, "{part}");
}
