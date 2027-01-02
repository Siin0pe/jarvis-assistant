//! One test per format, through `files.read`'s own function.

use std::fs::{self, File};
use std::io::{Cursor, Write as _};
use std::path::{Path, PathBuf};

use lopdf::content::{Content as Operations, Operation};
use lopdf::{Object, Stream, dictionary};
use rust_xlsxwriter::{Formula, Workbook};
use tokio_util::sync::CancellationToken;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::gathered::Gathered;
use super::{Document, epub, text};
use crate::error::FilesError;
use crate::look::{Content, read};

/// What `files.read` gives for the file at `path`.
fn read_text(path: &Path) -> String {
    let read = read(&path.to_string_lossy(), &CancellationToken::new()).expect("read");
    let Content::Text(text) = read else {
        panic!("a text, not {read:?}");
    };
    text
}

/// A ZIP package of `parts`, written as `name` in `folder`.
fn package(folder: &Path, name: &str, parts: &[(&str, &str)]) -> PathBuf {
    let path = folder.join(name);
    let mut writer = ZipWriter::new(File::create(&path).expect("created"));
    for (part, content) in parts {
        writer
            .start_file(*part, SimpleFileOptions::default())
            .expect("a part");
        writer.write_all(content.as_bytes()).expect("written");
    }
    writer.finish().expect("closed");
    path
}

#[test]
fn a_pdf_is_read_page_by_page_and_a_page_without_text_is_said() {
    let mut document = lopdf::Document::with_version("1.5");
    let pages_id = document.new_object_id();
    let font_id = document.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let mut kids: Vec<Object> = Vec::new();
    for words in [Some("Invoice"), None] {
        let operations = words.map_or_else(Vec::new, |words| {
            vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 12.into()]),
                Operation::new("Td", vec![72.into(), 720.into()]),
                Operation::new("Tj", vec![Object::string_literal(words)]),
                Operation::new("ET", vec![]),
            ]
        });
        let content = Operations { operations };
        let content_id = document.add_object(Stream::new(
            dictionary! {},
            content.encode().expect("encoded"),
        ));
        let page = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
        });
        kids.push(page.into());
    }
    let pages = dictionary! {
        "Type" => "Pages",
        "Kids" => kids,
        "Count" => 2,
        "Resources" => dictionary! { "Font" => dictionary! { "F1" => font_id } },
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
    };
    document.objects.insert(pages_id, Object::Dictionary(pages));
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    document.trailer.set("Root", catalog);
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("bill.PDF");
    document.save(&path).expect("saved");

    let text = read_text(&path);
    assert!(text.starts_with("[Page 1]\nInvoice"), "{text}");
    assert!(
        text.contains("[Page 2]\n[no text on this page: it may be a picture]"),
        "{text}"
    );

    // The same file, said encrypted: one refusal, not one note per page.
    let lock = document.add_object(dictionary! { "Filter" => "Standard" });
    document.trailer.set("Encrypt", lock);
    document.save(&path).expect("saved");
    let refused = read(&path.to_string_lossy(), &CancellationToken::new());
    assert!(
        matches!(&refused, Err(FilesError::Document { reason, .. }) if reason == "it is encrypted"),
        "{refused:?}"
    );
}

#[test]
fn a_word_document_gives_its_text() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = "<w:p><w:r><w:t>Bonjour à tous</w:t></w:r></w:p>";
    let path = jarvis_ooxml::fixture::write(dir.path(), &jarvis_ooxml::fixture::document(body))
        .expect("written");
    assert_eq!(read_text(&path), "[Page 1]\nBonjour à tous\n");
}

#[test]
fn a_presentation_gives_its_slides() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = package(
        dir.path(),
        "talk.pptx",
        &[
            (
                "ppt/presentation.xml",
                r#"<p:presentation xmlns:p="p" xmlns:r="r"><p:sldIdLst><p:sldId id="256" r:id="rId1"/></p:sldIdLst></p:presentation>"#,
            ),
            (
                "ppt/_rels/presentation.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Type="slide" Target="slides/slide1.xml"/></Relationships>"#,
            ),
            (
                "ppt/slides/slide1.xml",
                r#"<p:sld xmlns:p="p" xmlns:a="a"><a:p><a:r><a:t>Le plan</a:t></a:r></a:p></p:sld>"#,
            ),
        ],
    );
    assert_eq!(read_text(&path), "[Slide 1]\nLe plan\n");
}

#[test]
fn an_open_document_text_gives_its_paragraphs_without_comments_or_deletions() {
    let dir = tempfile::tempdir().expect("a folder");
    let content = concat!(
        r#"<office:document-content xmlns:office="o" xmlns:text="t"><office:body><office:text>"#,
        r#"<text:tracked-changes><text:p>Retiré</text:p></text:tracked-changes>"#,
        r#"<text:h>Titre</text:h>"#,
        r#"<text:p>Un<text:s text:c="2"/>deux<text:tab/><text:span>trois</text:span>"#,
        r#"<office:annotation><text:p>À revoir</text:p></office:annotation>"#,
        r#"<text:note><text:note-body><text:p>en note</text:p></text:note-body></text:note></text:p>"#,
        r#"<text:list><text:list-item><text:p>Point</text:p></text:list-item></text:list>"#,
        r#"</office:text></office:body></office:document-content>"#,
    );
    let path = package(dir.path(), "lettre.odt", &[("content.xml", content)]);
    assert_eq!(read_text(&path), "Titre\nUn  deux\ttrois en note\nPoint\n");
}

#[test]
fn an_open_document_table_gives_one_line_per_row() {
    let dir = tempfile::tempdir().expect("a folder");
    let content = concat!(
        r#"<office:document-content xmlns:office="o" xmlns:text="t" xmlns:table="b"><office:body>"#,
        r#"<office:text><table:table><table:table-column/><table:table-header-rows><table:table-row>"#,
        r#"<table:table-cell><text:p>Mot</text:p></table:table-cell>"#,
        r#"<table:table-cell><text:p>Sens</text:p></table:table-cell>"#,
        r#"</table:table-row></table:table-header-rows><table:table-row>"#,
        r#"<table:table-cell><text:p>chat</text:p></table:table-cell><table:covered-table-cell/>"#,
        r#"<table:table-cell><text:p>un<text:line-break/>animal</text:p><text:p>félin</text:p>"#,
        r#"</table:table-cell></table:table-row></table:table><text:p>Fin</text:p>"#,
        r#"</office:text></office:body></office:document-content>"#,
    );
    let path = package(dir.path(), "mots.odt", &[("content.xml", content)]);
    assert_eq!(
        read_text(&path),
        "Mot\tSens\nchat\t\tun animal félin\nFin\n"
    );
}

/// A book of two chapters, listed in its manifest against its reading order.
/// A hidden element closes itself in each head and body, and the table of
/// contents nests deep enough to overflow a reader that parses it. The first
/// chapter is stored as `first_part`.
fn novel(folder: &Path, first_part: &str) -> PathBuf {
    let chapter = |words: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><script src="a.js"/></head><body><script src="k.js"/><style/><p>{words}</p></body></html>"#
        )
    };
    let (first, second) = (chapter("Le&#160;début"), chapter("La fin"));
    let contents = format!(
        r#"<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><navMap>{}{}</navMap></ncx>"#,
        "<navPoint>".repeat(200_000),
        "</navPoint>".repeat(200_000),
    );
    package(
        folder,
        "roman.epub",
        &[
            ("mimetype", "application/epub+zip"),
            (
                "META-INF/container.xml",
                r#"<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
            ),
            (
                "content.opf",
                r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">x</dc:identifier><dc:title>Roman</dc:title><dc:language>fr</dc:language></metadata><manifest><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/><item id="b" href="b.xhtml" media-type="application/xhtml+xml"/><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/></manifest><spine toc="ncx"><itemref idref="a"/><itemref idref="b"/></spine></package>"#,
            ),
            ("b.xhtml", &second),
            (first_part, &first),
            ("toc.ncx", &contents),
        ],
    )
}

#[test]
fn a_book_gives_its_chapters_in_reading_order() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = novel(dir.path(), "a.xhtml");
    assert_eq!(
        read_text(&path),
        "[Chapter 1]\nLe\u{a0}début\n[Chapter 2]\nLa fin\n"
    );
}

#[test]
fn a_book_stops_at_the_markup_it_may_read_and_says_so() {
    let dir = tempfile::tempdir().expect("a folder");
    let within = |first_part: &str| {
        let bytes = fs::read(novel(dir.path(), first_part)).expect("read");
        let book = rbook::Epub::options()
            .skip_toc(true)
            .read(Cursor::new(bytes))
            .expect("a book");
        let mut out = Gathered::new(1_000);
        // Enough for one chapter, not for both.
        epub::chapters(&book, 250, &CancellationToken::new(), &mut out).expect("read");
        out.done()
    };
    let stopped = "[the rest of the book is not read: it is too large]\n";
    assert_eq!(
        within("a.xhtml"),
        format!("[Chapter 1]\nLe\u{a0}début\n{stopped}")
    );
    // A chapter that cannot be read counts too.
    assert_eq!(within("gone.xhtml"), stopped);
}

#[test]
fn a_rich_text_file_gives_its_text_without_the_markup() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("note.rtf");
    // All ASCII, so valid UTF-8: the extension must win over the text reader.
    let source =
        r"{\rtf1\ansi\ansicpg1252{\fonttbl{\f0 Arial;}}\f0 Caf\'e9 \b fort\b0\par Fin\par}";
    fs::write(&path, source).expect("written");
    let text = read_text(&path);
    assert!(text.starts_with("Café fort\nFin\n"), "{text:?}");
    assert!(!text.contains("Arial") && !text.contains('\\'), "{text:?}");
}

#[test]
fn a_doc_saved_as_text_is_read_in_its_encoding() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("lettre.doc");
    let page = "<p>L'été coûte 5 €</p>";
    let (western, _, _) = encoding_rs::WINDOWS_1252.encode(page);
    // UTF-16 as Windows writes it, its byte order mark first.
    let wide: Vec<u8> = format!("\u{feff}{page}")
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    for bytes in [page.as_bytes(), &western, &wide] {
        fs::write(&path, bytes).expect("written");
        assert_eq!(read_text(&path), format!("{page}\n"));
    }
}

/// A Word 97 document holding `text`, one byte per character: the header of
/// its main stream, then the one-piece table that says where the text is.
fn binary_word(text: &[u8]) -> Vec<u8> {
    const TEXT_AT: usize = 0x400;
    let length = u32::try_from(text.len()).expect("a short text");
    let mut main = vec![0; TEXT_AT];
    let mut put = |at: usize, bytes: &[u8]| main[at..at + bytes.len()].copy_from_slice(bytes);
    put(0x00, &0xA5EC_u16.to_le_bytes());
    put(0x02, &0x00C1_u16.to_le_bytes());
    put(0x06, &0x040C_u16.to_le_bytes());
    // The table stream is "1Table".
    put(0x0A, &0x0200_u16.to_le_bytes());
    put(0x4C, &length.to_le_bytes());
    // The piece table starts the table stream and holds 21 bytes.
    put(0x01A6, &21_u32.to_le_bytes());
    main.extend_from_slice(text);
    let place = 0x4000_0000 | u32::try_from(TEXT_AT * 2).expect("small");
    let mut table = vec![2];
    for word in [16, 0, length] {
        table.extend_from_slice(&word.to_le_bytes());
    }
    table.extend_from_slice(&[0, 0]);
    table.extend_from_slice(&place.to_le_bytes());
    table.extend_from_slice(&[0, 0]);
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).expect("a compound file");
    for (name, content) in [("WordDocument", main), ("1Table", table)] {
        let mut stream = file.create_stream(name).expect("a stream");
        stream.write_all(&content).expect("written");
    }
    file.flush().expect("flushed");
    file.into_inner().into_inner()
}

#[test]
fn an_old_word_document_gives_its_text() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("lettre.doc");
    fs::write(&path, binary_word(b"Caf\xe9\rFin\r")).expect("written");
    assert_eq!(read_text(&path), "Café\nFin\n");
}

#[test]
fn a_doc_that_is_rich_text_or_plain_text_is_still_read() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("export.doc");
    fs::write(&path, r"{\rtf1\ansi Bonjour\par}").expect("written");
    let text = read_text(&path);
    assert!(text.starts_with("Bonjour"), "{text:?}");
    fs::write(&path, "<html>Bonjour</html>").expect("written");
    assert_eq!(read_text(&path), "<html>Bonjour</html>\n");
}

#[test]
fn a_rich_text_file_says_what_its_text_lacks_or_holds_too_much() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("note.rtf");
    let source = r"{\rtf1\ansi A{\deleted B}{\shp{\*\shpinst{\shptxt C\par}}}\par}";
    fs::write(&path, source).expect("written");
    let text = read_text(&path);
    assert!(
        text.starts_with(
            "[the text boxes of this file are not read]\n\
             [its tracked deletions are read as part of the text]\nAB"
        ),
        "{text:?}"
    );
}

#[test]
fn a_rich_text_file_the_parser_cannot_bound_is_refused() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("deep.rtf");
    let deep = format!(r"{{\rtf1 {}{}}}", "{".repeat(300), "}".repeat(300));
    let breaks = format!(r"{{\rtf1 {}}}", "\\\r\n".repeat(300));
    for source in [deep, breaks] {
        fs::write(&path, source).expect("written");
        let refused = read(&path.to_string_lossy(), &CancellationToken::new());
        assert!(refused.is_err(), "{refused:?}");
    }
    // An escaped brace opens no group.
    let escaped = format!(r"{{\rtf1 {}}}", r"\{".repeat(300));
    fs::write(&path, escaped).expect("written");
    assert!(read_text(&path).starts_with("{{{"));
}

#[test]
fn a_damaged_document_of_each_new_kind_is_refused() {
    let dir = tempfile::tempdir().expect("a folder");
    for name in ["a.doc", "a.odt", "a.epub", "a.rtf"] {
        let path = dir.path().join(name);
        // A `\'` without its two digits: broken RTF, and no other kind.
        fs::write(&path, r"{\rtf1 \'zz}").expect("written");
        let refused = read(&path.to_string_lossy(), &CancellationToken::new());
        assert!(refused.is_err(), "{name}: {refused:?}");
    }
}

#[test]
fn a_workbook_gives_a_formula_with_no_saved_result_as_written() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("budget.xlsx");
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    // No saved result: the library writes "0" otherwise.
    sheet.set_formula_result_default("");
    sheet.write(0, 0, "Loyer").expect("written");
    sheet.write(0, 1, 700).expect("written");
    sheet.write(2, 0, "Total").expect("written");
    sheet
        .write_formula(2, 1, Formula::new("=SUM(B1:B2)"))
        .expect("written");
    // Alone in its row: no value puts it in the range of the values.
    sheet
        .write_formula(3, 3, Formula::new("=B3*2"))
        .expect("written");
    workbook.save(&path).expect("saved");

    assert_eq!(
        read_text(&path),
        "[Sheet \"Sheet1\"]\n1: Loyer\t700\n\
         3: Total\t=SUM(B1:B2) (not computed yet)\n\
         4: \t\t\t=B3*2 (not computed yet)\n"
    );
}

/// A workbook of one sheet `S`, as `calculation` and the XML of its row 1 say.
fn one_row(folder: &Path, calculation: &str, cells: &str) -> PathBuf {
    let workbook = format!(
        r#"<workbook xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="S" sheetId="1" r:id="rId1"/></sheets>{calculation}</workbook>"#
    );
    let sheet =
        format!(r#"<worksheet><sheetData><row r="1">{cells}</row></sheetData></worksheet>"#);
    package(
        folder,
        "row.xlsx",
        &[
            (
                "[Content_Types].xml",
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#,
            ),
            (
                "_rels/.rels",
                r#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
            ),
            ("xl/workbook.xml", &workbook),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            ("xl/worksheets/sheet1.xml", &sheet),
        ],
    )
}

#[test]
fn a_saved_result_that_may_be_old_is_not_given_as_the_total() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = one_row(
        dir.path(),
        r#"<calcPr fullCalcOnLoad="1"/>"#,
        r#"<c r="A1"><f>1+1</f><v>9</v></c>"#,
    );
    assert_eq!(
        read_text(&path),
        "[Sheet \"S\"]\n1: =1+1 (not computed yet)\n"
    );
}

#[test]
fn a_formula_whose_result_is_an_empty_text_is_an_empty_cell() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = one_row(
        dir.path(),
        "",
        r#"<c r="A1" t="str"><f>IF(C1=3,"","x")</f><v></v></c><c r="B1"><f>1+1</f></c><c r="C1"><v>3</v></c>"#,
    );
    assert_eq!(
        read_text(&path),
        "[Sheet \"S\"]\n1: \t=1+1 (not computed yet)\t3\n"
    );
}

#[test]
fn an_open_document_spreadsheet_is_read() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = package(
        dir.path(),
        "notes.ods",
        &[
            ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
            ("META-INF/manifest.xml", "<manifest:manifest/>"),
            (
                "content.xml",
                r#"<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:spreadsheet><table:table table:name="Notes"><table:table-row><table:table-cell office:value-type="string"><text:p>Maths</text:p></table:table-cell><table:table-cell office:value-type="float" office:value="15"><text:p>15</text:p></table:table-cell><table:table-cell table:formula="of:=[.B1]*2"/></table:table-row></table:table></office:spreadsheet></office:body></office:document-content>"#,
            ),
        ],
    );
    assert_eq!(
        read_text(&path),
        "[Sheet \"Notes\"]\n1: Maths\t15\t=[.B1]*2 (not computed yet)\n"
    );
}

/// One record of the old binary workbook (BIFF8).
fn record(stream: &mut Vec<u8>, kind: u16, data: &[u8]) {
    stream.extend(kind.to_le_bytes());
    stream.extend(u16::try_from(data.len()).expect("small").to_le_bytes());
    stream.extend(data);
}

/// The first record of a part of the workbook: the globals or a sheet.
fn start(stream: &mut Vec<u8>, part: u16) {
    let mut data = Vec::new();
    data.extend(0x0600_u16.to_le_bytes());
    data.extend(part.to_le_bytes());
    data.extend([0; 12]);
    record(stream, 0x0809, &data);
}

#[test]
fn an_old_excel_workbook_is_read() {
    let mut stream = Vec::new();
    start(&mut stream, 0x0005);
    // Where the sheet starts: after this record (13 bytes) and the end of
    // the globals (4).
    let sheet_at = u32::try_from(stream.len() + 13 + 4).expect("small");
    let mut named = sheet_at.to_le_bytes().to_vec();
    named.extend([0, 0, 1, 0, b'S']);
    record(&mut stream, 0x0085, &named);
    record(&mut stream, 0x000A, &[]);
    start(&mut stream, 0x0010);
    let mut number = vec![0; 6];
    number.extend(42.5_f64.to_le_bytes());
    record(&mut stream, 0x0203, &number);
    record(&mut stream, 0x000A, &[]);
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).expect("a file");
    file.create_stream("/Workbook")
        .expect("a stream")
        .write_all(&stream)
        .expect("written");
    file.flush().expect("flushed");
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("old.xls");
    fs::write(&path, file.into_inner().into_inner()).expect("written");

    assert_eq!(read_text(&path), "[Sheet \"S\"]\n1: 42.5\n");
}

#[test]
fn a_csv_that_is_not_utf_8_keeps_its_accents() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("liste.csv");
    // « é;è » as Windows-1252 writes it.
    fs::write(&path, b"\xe9;\xe8\n").expect("written");
    assert_eq!(read_text(&path), "é;è\n");
    // The same bytes under a name that says nothing of them.
    let other = dir.path().join("liste.txt");
    fs::write(&other, b"\xe9;\xe8\n").expect("written");
    let refused = read(&other.to_string_lossy(), &CancellationToken::new());
    assert!(
        matches!(refused, Err(FilesError::NotText(_))),
        "{refused:?}"
    );
}

#[test]
fn a_long_document_stops_at_its_limit_and_says_so_and_a_cancelled_read_stops() {
    let dir = tempfile::tempdir().expect("a folder");
    let body = "<w:p><w:r><w:t>ééééééééééééééé</w:t></w:r></w:p>";
    let path = jarvis_ooxml::fixture::write(dir.path(), &jarvis_ooxml::fixture::document(body))
        .expect("written");
    let cancel = CancellationToken::new();
    // 16 falls inside a letter of two bytes.
    let bytes = fs::read(&path).expect("read");
    let cut = text(Document::Word, &path, bytes.clone(), 16, &cancel).expect("read");
    assert_eq!(
        cut,
        "[Page 1]\nééé\n[the text stops here: only its first 16 B are given]"
    );
    cancel.cancel();
    let cancelled = text(Document::Word, &path, bytes, 1024, &cancel);
    assert!(
        matches!(cancelled, Err(FilesError::Cancelled)),
        "{cancelled:?}"
    );
}

#[test]
fn a_part_too_large_is_refused_whatever_its_name_and_what_stands_before_the_archive() {
    let dir = tempfile::tempdir().expect("a folder");
    let large = "a".repeat(usize::try_from(jarvis_ooxml::MAX_PART_BYTES).expect("small") + 1);
    let path = package(
        dir.path(),
        "bomb.xlsx",
        &[("xl/worksheets/sheet1.dat", &large)],
    );
    let mut bytes = vec![0];
    bytes.extend(fs::read(&path).expect("read"));
    fs::write(&path, bytes).expect("written");
    let refused = read(&path.to_string_lossy(), &CancellationToken::new())
        .expect_err("refused")
        .to_string();
    assert!(
        refused.contains("a part holds more than 64 MiB"),
        "{refused}"
    );
}
