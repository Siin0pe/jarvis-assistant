//! A `.docx` file as OOXML, without Office: its visible text page by page,
//! and a new Word document written from blocks.

use std::path::{Path, PathBuf};

use crate::error::Error;
use crate::package::Package;
use crate::xml::{self, Document as XmlDocument, Element, Node, is_xml_char};

/// The part that holds a Word document's text.
pub const WORD_PART: &str = "word/document.xml";

/// The XML declaration every part of a document this crate writes carries.
const DECLARATION: &str = r#"xml version="1.0" encoding="UTF-8" standalone="yes""#;

/// The `WordprocessingML` namespace.
const WORD_NAMESPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// The package's content types.
const CONTENT_TYPES: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
    r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
    r#"<Default Extension="xml" ContentType="application/xml"/>"#,
    r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
    "</Types>"
);

/// The package's relationship to its main part.
const RELATIONSHIPS: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>"#,
    "</Relationships>"
);

/// One page of a Word document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The page's number, 1-based.
    pub number: u32,
    /// The page's visible text, without trailing whitespace.
    pub text: String,
}

/// One block of a Word document this crate writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// The document's title.
    Title(String),
    /// A section heading.
    Heading(String),
    /// A sub-section heading.
    Subheading(String),
    /// One bullet of a list.
    Bullet(String),
    /// A paragraph of text.
    Paragraph(String),
}

/// The whole visible text of a closed Word document named by `path`.
///
/// Deleted text and field codes are left out, a text box is read once, and
/// each paragraph ends with a line break.
///
/// # Errors
///
/// [`Error::Path`] when the path cannot be resolved, [`Error::Invalid`] when
/// it is not a `.docx` file, [`Error::Io`] when the file cannot be read, and
/// [`Error::Document`] when it is not a Word package or its XML cannot be
/// read.
pub fn read(path: &str) -> Result<String, Error> {
    let path = document_path(path)?;
    let document = load(&path)?;
    Ok(text_of(&document))
}

/// The visible text of a closed Word document at `path`, page by page.
///
/// A page starts where the document carries a page break: an explicit
/// `w:br w:type="page"`, a `w:lastRenderedPageBreak` Word recorded, or a
/// `w:pageBreakBefore` paragraph property. A document with none of these is
/// one page; a section break of the `nextPage` kind is not read as one.
///
/// # Errors
///
/// [`Error::Io`] when the file cannot be read, and [`Error::Document`] when it
/// is not a Word package or its XML cannot be read.
pub fn read_pages(path: &Path) -> Result<Vec<Page>, Error> {
    // A copy: the package owns its path, the caller keeps using its own.
    pages_in(&Package::new(path.to_path_buf()))
}

/// [`read_pages`], of a package the caller built.
///
/// # Errors
///
/// Those of [`load`].
pub fn pages_in(package: &Package) -> Result<Vec<Page>, Error> {
    Ok(pages_of(&body(package)?))
}

/// Reads and parses the main part of a Word package.
///
/// # Errors
///
/// [`Error::Io`] when the file cannot be read, and [`Error::Document`] when it
/// is not a `ZIP` archive, has no `word/document.xml`, or that part is not a
/// Word body.
pub fn load(path: &Path) -> Result<XmlDocument, Error> {
    // A copy: the package owns its path, the caller keeps using its own.
    body(&Package::new(path.to_path_buf()))
}

fn body(package: &Package) -> Result<XmlDocument, Error> {
    let path = package.path();
    let bytes = package.read_part(WORD_PART)?;
    let document = xml::parse(&bytes).map_err(|error| Error::Document {
        path: display(path),
        reason: error.to_string(),
    })?;
    let root = document.root().ok_or_else(no_body)?;
    if root.name != "w:document" || root.child("w:body").is_none() {
        return Err(Error::Document {
            path: display(path),
            reason: "word/document.xml is not a Word document body".to_owned(),
        });
    }
    Ok(document)
}

/// The file's canonical path, checked to be a `.docx` file.
///
/// # Errors
///
/// [`Error::Path`] when the path cannot be resolved, [`Error::Io`] when its
/// metadata cannot be read, and [`Error::Invalid`] when it is not a `.docx`
/// file.
pub fn document_path(path: &str) -> Result<PathBuf, Error> {
    let canonical = std::fs::canonicalize(path).map_err(|source| Error::Path {
        path: path.to_owned(),
        source,
    })?;
    let metadata = std::fs::metadata(&canonical).map_err(|source| Error::Io {
        path: display(&canonical),
        source,
    })?;
    if !metadata.is_file() {
        return Err(Error::Invalid(format!("{path:?} is not a file")));
    }
    let extension = canonical.extension().and_then(std::ffi::OsStr::to_str);
    if !extension.is_some_and(|extension| extension.eq_ignore_ascii_case("docx")) {
        return Err(Error::Invalid(format!("{path:?} is not a .docx file")));
    }
    Ok(canonical)
}

/// Writes a new Word document at `path` from `blocks`, replacing the file if
/// it exists.
///
/// The sheet is one continuous document with no page break: `A4`, 20 mm
/// margins, a 16 pt title, 12 pt and 11 pt headings, and 10 pt body text.
///
/// # Errors
///
/// [`Error::Path`] when the folder cannot be resolved, [`Error::Invalid`] when
/// the path is not an absolute `.docx` file name or is a symbolic link,
/// [`Error::Io`] when the file cannot be written, and [`Error::Document`]
/// when it is read-only or its package cannot be built.
pub fn write(path: &str, blocks: &[Block]) -> Result<(), Error> {
    let path = new_document_path(path)?;
    let document = document_of(blocks);
    let bytes = document.to_bytes().map_err(|error| Error::Document {
        path: display(&path),
        reason: error.to_string(),
    })?;
    let parts: [(&str, &[u8]); 3] = [
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", RELATIONSHIPS.as_bytes()),
        (WORD_PART, &bytes),
    ];
    Package::new(path).write(&parts)
}

/// The path of a `.docx` file to write that may not exist yet: its folder is
/// canonical, and the file must not be a symbolic link or a folder.
fn new_document_path(path: &str) -> Result<PathBuf, Error> {
    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return Err(Error::Invalid(format!("{path:?} is not an absolute path")));
    }
    let name = candidate
        .file_name()
        .ok_or_else(|| Error::Invalid(format!("{path:?} is not a file path")))?;
    if !name
        .to_string_lossy()
        .to_ascii_lowercase()
        .ends_with(".docx")
    {
        return Err(Error::Invalid(format!("{path:?} is not a .docx file")));
    }
    let folder = candidate
        .parent()
        .ok_or_else(|| Error::Invalid(format!("{path:?} has no folder")))?;
    let folder = std::fs::canonicalize(folder).map_err(|source| Error::Path {
        path: path.to_owned(),
        source,
    })?;
    let target = folder.join(Path::new(name));
    match std::fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(Error::Invalid(format!("{path:?} is a symbolic link")))
        }
        Ok(metadata) if metadata.is_dir() => Err(Error::Invalid(format!("{path:?} is a folder"))),
        Ok(_) => Ok(target),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(target),
        Err(source) => Err(Error::Io {
            path: path.to_owned(),
            source,
        }),
    }
}

/// One thing a walk of the body meets, in reading order.
enum Piece {
    Text(String),
    Char(char),
    /// `w:br w:type="page"`: a line break in the whole text, a new page by
    /// pages.
    PageBreak,
    /// A page start Word recorded or a paragraph asks for, which breaks no
    /// line.
    PageStart,
}

/// The one walk of the visible body, shared by both readings. Left out:
/// deleted text, field codes, tab stop definitions (their `w:tab` is no tab),
/// and `mc:Fallback`, what `mc:Choice` holds, for an older program. Word writes
/// some emoji in `mc:Choice` as a `w16se:symEx` code point, read here since
/// their `w:t` is only in the fallback.
fn walk(element: &Element, visit: &mut impl FnMut(Piece)) {
    for child in element.elements() {
        match child.name.as_str() {
            "w:del" | "w:instrText" | "w:tabs" | "mc:Fallback" => {}
            "w:t" => visit(Piece::Text(child.text())),
            "w:tab" => visit(Piece::Char('\t')),
            "w:br"
                if child
                    .attr("w:type")
                    .is_some_and(|kind| kind.eq_ignore_ascii_case("page")) =>
            {
                visit(Piece::PageBreak);
            }
            "w:br" | "w:cr" => visit(Piece::Char('\n')),
            "w:noBreakHyphen" => visit(Piece::Char('-')),
            "w16se:symEx" => {
                if let Some(character) = symbol_of(child) {
                    visit(Piece::Char(character));
                }
            }
            "w:lastRenderedPageBreak" | "w:pageBreakBefore" => visit(Piece::PageStart),
            "w:p" => {
                walk(child, visit);
                visit(Piece::Char('\n'));
            }
            _ => walk(child, visit),
        }
    }
}

/// The character a `w16se:symEx` names by its hexadecimal code point.
fn symbol_of(element: &Element) -> Option<char> {
    let code = element.attr("w16se:char")?;
    u32::from_str_radix(code, 16).ok().and_then(char::from_u32)
}

/// The whole visible text, a line break after each paragraph.
fn text_of(document: &XmlDocument) -> String {
    let mut text = String::new();
    if let Some(root) = document.root() {
        walk(root, &mut |piece| match piece {
            Piece::Text(part) => text.push_str(&part),
            Piece::Char(character) => text.push(character),
            Piece::PageBreak => text.push('\n'),
            Piece::PageStart => {}
        });
    }
    trim_end(text)
}

/// The visible text page by page, a page starting at each page break.
fn pages_of(document: &XmlDocument) -> Vec<Page> {
    let mut pages = Vec::new();
    let mut page = String::new();
    if let Some(root) = document.root() {
        walk(root, &mut |piece| match piece {
            Piece::Text(part) => page.push_str(&part),
            Piece::Char(character) => page.push(character),
            // A break on a page that holds nothing makes no blank page.
            Piece::PageBreak | Piece::PageStart => {
                if !page.trim().is_empty() {
                    pages.push(std::mem::take(&mut page));
                }
            }
        });
    }
    pages.push(page);
    pages
        .into_iter()
        .map(trim_end)
        .enumerate()
        .map(|(index, text)| Page {
            number: u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX),
            text,
        })
        .collect()
}

/// The document this crate writes, from its blocks.
fn document_of(blocks: &[Block]) -> XmlDocument {
    let mut body = Element::new("w:body");
    for block in blocks {
        body.push(paragraph(block));
    }
    body.push(section_properties());
    let mut root = Element::new("w:document");
    root.set_attr("xmlns:w", WORD_NAMESPACE);
    root.push(body);
    XmlDocument {
        nodes: vec![Node::Decl(DECLARATION.to_owned()), Node::Element(root)],
    }
}

/// One block as a Word paragraph, with its direct formatting.
fn paragraph(block: &Block) -> Element {
    let (text, kind) = match block {
        Block::Title(text) => (text, ParagraphKind::Title),
        Block::Heading(text) => (text, ParagraphKind::Heading),
        Block::Subheading(text) => (text, ParagraphKind::Subheading),
        Block::Bullet(text) => (text, ParagraphKind::Bullet),
        Block::Paragraph(text) => (text, ParagraphKind::Paragraph),
    };
    let mut paragraph = Element::new("w:p");
    let mut properties = Element::new("w:pPr");
    let (before, after) = match kind {
        ParagraphKind::Title => (0, 160),
        ParagraphKind::Heading => (200, 80),
        ParagraphKind::Subheading => (160, 60),
        ParagraphKind::Bullet | ParagraphKind::Paragraph => (0, 80),
    };
    spacing(&mut properties, before, after);
    if kind == ParagraphKind::Bullet {
        properties.push(indent(360, 180));
    }
    if !properties.children.is_empty() {
        paragraph.push(properties);
    }
    let mut run = Element::new("w:r");
    let mut run_properties = Element::new("w:rPr");
    if kind.is_heading() {
        run_properties.push(Element::new("w:b"));
    }
    let size = match kind {
        ParagraphKind::Title => "32",
        ParagraphKind::Heading => "24",
        ParagraphKind::Subheading => "22",
        ParagraphKind::Bullet | ParagraphKind::Paragraph => "20",
    };
    run_properties.push(size_element(size));
    run.push(run_properties);
    let text = if kind == ParagraphKind::Bullet {
        format!("• {text}")
    } else {
        text.clone()
    };
    push_run_text(&mut run, &text);
    paragraph.push(run);
    paragraph
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParagraphKind {
    Title,
    Heading,
    Subheading,
    Bullet,
    Paragraph,
}

impl ParagraphKind {
    const fn is_heading(self) -> bool {
        matches!(self, Self::Title | Self::Heading | Self::Subheading)
    }
}

fn spacing(properties: &mut Element, before: u32, after: u32) {
    let mut spacing = Element::new("w:spacing");
    spacing.set_attr("w:before", &before.to_string());
    spacing.set_attr("w:after", &after.to_string());
    properties.push(spacing);
}

fn indent(left: u32, hanging: u32) -> Element {
    let mut indent = Element::new("w:ind");
    indent.set_attr("w:left", &left.to_string());
    indent.set_attr("w:hanging", &hanging.to_string());
    indent
}

fn size_element(half_points: &str) -> Element {
    let mut size = Element::new("w:sz");
    size.set_attr("w:val", half_points);
    size
}

/// The page size and margins of the sheet: `A4` with 20 mm margins.
fn section_properties() -> Element {
    let mut properties = Element::new("w:sectPr");
    let mut page = Element::new("w:pgSz");
    page.set_attr("w:w", "11906");
    page.set_attr("w:h", "16838");
    properties.push(page);
    let mut margin = Element::new("w:pgMar");
    for (name, value) in [
        ("w:top", "1134"),
        ("w:right", "1134"),
        ("w:bottom", "1134"),
        ("w:left", "1134"),
        ("w:header", "0"),
        ("w:footer", "0"),
        ("w:gutter", "0"),
    ] {
        margin.set_attr(name, value);
    }
    properties.push(margin);
    properties
}

/// Adds text to a run as `w:t`, with `w:br` and `w:tab` where the text carries
/// a line break or a tab.
fn push_run_text(run: &mut Element, text: &str) {
    let mut part = String::new();
    for character in text.chars() {
        match character {
            '\n' => {
                push_text(run, &mut part);
                run.push(Element::new("w:br"));
            }
            '\t' => {
                push_text(run, &mut part);
                run.push(Element::new("w:tab"));
            }
            other if is_xml_char(other) => part.push(other),
            _ => {}
        }
    }
    push_text(run, &mut part);
}

fn push_text(run: &mut Element, part: &mut String) {
    if part.is_empty() {
        return;
    }
    let mut text = Element::new("w:t");
    text.set_attr("xml:space", "preserve");
    text.children.push(Node::Text(std::mem::take(part)));
    run.push(text);
}

/// The refusal of a document whose main part has no Word body.
fn no_body() -> Error {
    Error::Invalid("the document has no Word body".to_owned())
}

fn trim_end(mut text: String) -> String {
    let end = text.trim_end_matches('\n').len();
    text.truncate(end);
    text
}

fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests;
