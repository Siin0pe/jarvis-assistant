//! Small `OOXML` packages built by the tests, so no binary fixture is
//! committed.

use std::fs::File;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// The package's content types.
pub(crate) const CONTENT_TYPES: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
    r#"<Default Extension="xml" ContentType="application/xml"/>"#,
    r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
    "</Types>"
);

/// The package's relationship to its main part.
pub(crate) const RELATIONSHIPS: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>"#,
    "</Relationships>"
);

/// The main part of a Word document with `body` inside `w:body`.
pub(crate) fn document(body: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
            "<w:body>{}</w:body></w:document>"
        ),
        body
    )
}

/// Writes a `.docx` package holding `document` into `dir`.
pub(crate) fn write(dir: &Path, document: &str) -> PathBuf {
    let path = dir.join("document.docx");
    let file = File::create(&path).expect("the fixture is created");
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, content) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", RELATIONSHIPS),
        ("word/document.xml", document),
    ] {
        writer
            .start_file(name, options)
            .expect("the fixture part starts");
        writer
            .write_all(content.as_bytes())
            .expect("the fixture part is written");
    }
    writer.finish().expect("the fixture package ends");
    path
}

/// One part of the package at `path`, decompressed.
pub(crate) fn part(path: &Path, name: &str) -> Vec<u8> {
    let file = File::open(path).expect("the fixture opens");
    let mut archive = ZipArchive::new(file).expect("the fixture is a package");
    let mut entry = archive.by_name(name).expect("the part exists");
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).expect("the part is read");
    bytes
}
