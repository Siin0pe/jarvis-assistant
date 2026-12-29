//! The Word document crate on small packages the tests build themselves.

use std::path::Path;

use super::{Block, Error, WORD_PART, read, read_pages, write};
use crate::fixture;

fn text_of_path(path: &Path) -> &str {
    path.to_str().expect("the fixture path is UTF-8")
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
        read(text_of_path(&path)).expect("the document reads"),
        "Bonjour\nnouveau\ncellule"
    );
    assert_eq!(read_pages(&path).expect("the document reads").len(), 1);
}

#[test]
fn a_document_is_read_page_by_page() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = concat!(
        r"<w:p><w:r><w:t>Première page</w:t></w:r></w:p>",
        r#"<w:p><w:r><w:t>Suite</w:t></w:r><w:r><w:br w:type="page"/><w:t>Deuxième page</w:t></w:r></w:p>"#,
        r"<w:p><w:r><w:lastRenderedPageBreak/><w:t>Troisième page</w:t></w:r></w:p>"
    );
    let path =
        fixture::write(dir.path(), &fixture::document(body)).expect("the fixture is written");
    let pages = read_pages(&path).expect("the document reads");
    let texts: Vec<(u32, &str)> = pages
        .iter()
        .map(|page| (page.number, page.text.as_str()))
        .collect();
    assert_eq!(
        texts,
        [
            (1, "Première page\nSuite"),
            (2, "Deuxième page"),
            (3, "Troisième page")
        ]
    );
}

#[test]
fn a_text_box_is_read_once() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = concat!(
        r#"<w:p><w:r><mc:AlternateContent xmlns:mc="mc">"#,
        r#"<mc:Choice Requires="wps"><w:drawing><w:txbxContent>"#,
        r"<w:p><w:r><w:t>Encadré</w:t></w:r></w:p>",
        r"</w:txbxContent></w:drawing></mc:Choice>",
        r"<mc:Fallback><w:pict><w:txbxContent>",
        r"<w:p><w:r><w:t>Encadré</w:t></w:r></w:p>",
        r"</w:txbxContent></w:pict></mc:Fallback>",
        r"</mc:AlternateContent></w:r></w:p>"
    );
    let path =
        fixture::write(dir.path(), &fixture::document(body)).expect("the fixture is written");
    assert_eq!(
        read(text_of_path(&path)).expect("the document reads"),
        "Encadré"
    );
    let pages = read_pages(&path).expect("the document reads");
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].text, "Encadré");
}

#[test]
fn an_emoji_written_as_a_code_point_is_read() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = concat!(
        r#"<w:p><w:r><w:t>Bravo </w:t><mc:AlternateContent xmlns:mc="mc">"#,
        r#"<mc:Choice Requires="w16se">"#,
        r#"<w16se:symEx w16se:font="Segoe UI Emoji" w16se:char="1F60A"/></mc:Choice>"#,
        r"<mc:Fallback><w:t>😊</w:t></mc:Fallback>",
        r"</mc:AlternateContent></w:r></w:p>"
    );
    let path =
        fixture::write(dir.path(), &fixture::document(body)).expect("the fixture is written");
    assert_eq!(
        read(text_of_path(&path)).expect("the document reads"),
        "Bravo 😊"
    );
    let pages = read_pages(&path).expect("the document reads");
    assert_eq!(pages[0].text, "Bravo 😊");
}

#[test]
fn tab_stops_add_no_tab() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = concat!(
        r#"<w:p><w:pPr><w:tabs><w:tab w:val="left" w:pos="720"/>"#,
        r#"<w:tab w:val="right" w:pos="9000"/></w:tabs></w:pPr>"#,
        r"<w:r><w:t>Nom</w:t><w:tab/><w:t>Note</w:t></w:r></w:p>",
        r"<w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>Suite</w:t></w:r></w:p>"
    );
    let path =
        fixture::write(dir.path(), &fixture::document(body)).expect("the fixture is written");
    assert_eq!(
        read(text_of_path(&path)).expect("the document reads"),
        "Nom\tNote\nSuite"
    );
    let pages = read_pages(&path).expect("the document reads");
    let texts: Vec<&str> = pages.iter().map(|page| page.text.as_str()).collect();
    assert_eq!(texts, ["Nom\tNote", "Suite"]);
}

#[test]
fn a_sheet_is_written_and_read_back() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("sheet.docx");
    let path = text_of_path(&path);
    write(
        path,
        &[
            Block::Title("Fiche de révision".to_owned()),
            Block::Heading("Notions".to_owned()),
            Block::Subheading("Définitions".to_owned()),
            Block::Bullet("Une notion".to_owned()),
            Block::Paragraph("Source : page 3.".to_owned()),
        ],
    )
    .expect("the sheet is written");
    assert_eq!(
        read(path).expect("the sheet reads"),
        "Fiche de révision\nNotions\nDéfinitions\n• Une notion\nSource : page 3."
    );
    let xml =
        String::from_utf8(fixture::part(Path::new(path), WORD_PART).expect("the fixture is read"))
            .expect("the part is UTF-8");
    assert!(xml.contains(r#"<w:sz w:val="32"/>"#), "{xml}");
    assert!(xml.contains("<w:sectPr>"), "{xml}");
    assert!(xml.contains("• Une notion"), "{xml}");
}

#[test]
fn a_file_that_is_not_a_docx_is_refused() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("notes.txt");
    std::fs::write(&path, "not a document").expect("the file is written");
    let error = read(text_of_path(&path)).expect_err("the extension is refused");
    assert!(
        matches!(&error, Error::Invalid(message) if message.contains(".docx")),
        "{error:?}"
    );
}

#[test]
fn a_sheet_that_is_not_a_docx_is_refused() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("notes.txt");
    let path = text_of_path(&path);
    let error =
        write(path, &[Block::Title("Fiche".to_owned())]).expect_err("the extension is refused");
    assert!(
        matches!(&error, Error::Invalid(message) if message.contains(".docx")),
        "{error:?}"
    );
    assert!(!Path::new(path).exists());
}

#[test]
fn a_relative_path_is_refused() {
    let error = write("sheet.docx", &[Block::Title("Fiche".to_owned())])
        .expect_err("a relative path is refused");
    assert!(
        matches!(&error, Error::Invalid(message) if message.contains("not an absolute path")),
        "{error:?}"
    );
}

#[test]
fn a_file_that_is_not_a_package_is_refused() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("broken.docx");
    std::fs::write(&path, "not a zip archive").expect("the file is written");
    let error = read(text_of_path(&path)).expect_err("the package is refused");
    assert!(matches!(error, Error::Document { .. }), "{error:?}");
}
