//! A document printed to A4 PDF pages, written with `lopdf`: the layout of
//! [`layout`] drawn with the standard fonts, so the file needs no browser and
//! embeds no font.

use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Object, Stream, StringFormat, dictionary, text_string};

use crate::document::Document;
use crate::error::StudyError;

mod font;
mod layout;
mod style;
mod wrap;

use self::font::{Font, encode};
use self::style::{BAR, CONTENT_WIDTH, Line, MARGIN, MUTED, PAGE_HEIGHT, PAGE_WIDTH, Rgb};

/// The footer's size in points.
const FOOTER_SIZE: f32 = 8.0;

/// The PDF file of `document`.
///
/// # Errors
///
/// [`StudyError::Render`] when `lopdf` cannot encode a page or the file.
pub(crate) fn render(document: &Document) -> Result<Vec<u8>, StudyError> {
    let pages = layout::paginate(&layout::lines(document));
    let mut pdf = lopdf::Document::with_version("1.5");
    let tree_id = pdf.new_object_id();
    let mut fonts = Dictionary::new();
    for font in Font::ALL {
        let id = pdf.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => font.base_name(),
            "Encoding" => "WinAnsiEncoding"
        });
        fonts.set(font.resource(), id);
    }
    let count = pages.len();
    let mut kids = Vec::with_capacity(count);
    for (index, page) in pages.iter().enumerate() {
        let mut operations = Vec::new();
        for (top, line) in page {
            draw_line(&mut operations, *top, line);
        }
        footer(&mut operations, &document.title, index + 1, count);
        let content = Content { operations }
            .encode()
            .map_err(|error| StudyError::Render(error.to_string()))?;
        let content_id = pdf.add_object(Stream::new(dictionary! {}, content));
        let page_id = pdf.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => tree_id,
            "Contents" => content_id,
            // Direct, not a reference: a reader that does not follow an
            // indirect `/Resources` still finds the fonts.
            "Resources" => dictionary! { "Font" => fonts.clone() }
        });
        kids.push(Object::from(page_id));
    }
    let tree = dictionary! {
        "Type" => "Pages",
        "Kids" => kids,
        "Count" => i64::try_from(count).unwrap_or(i64::MAX),
        "MediaBox" => vec![
            Object::from(0),
            Object::from(0),
            Object::from(PAGE_WIDTH),
            Object::from(PAGE_HEIGHT)
        ]
    };
    pdf.objects.insert(tree_id, Object::Dictionary(tree));
    let catalog_id = pdf.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => tree_id
    });
    let info_id = pdf.add_object(dictionary! {
        "Title" => text_string(&document.title),
        "Producer" => text_string("Jarvis")
    });
    pdf.trailer.set("Root", catalog_id);
    pdf.trailer.set("Info", info_id);
    pdf.compress();
    let mut bytes = Vec::new();
    pdf.save_to(&mut bytes)
        .map_err(|error| StudyError::Render(error.to_string()))?;
    Ok(bytes)
}

/// Draws one line whose top is `top` points below the top of the page: its
/// band, its bar, then its text.
fn draw_line(operations: &mut Vec<Operation>, top: f32, line: &Line) {
    let bottom = PAGE_HEIGHT - top - line.height;
    if let Some(fill) = line.fill {
        rectangle(
            operations,
            fill.color,
            MARGIN,
            bottom,
            CONTENT_WIDTH,
            line.height,
        );
        if let Some(bar) = fill.bar {
            rectangle(operations, bar, MARGIN, bottom, BAR, line.height);
        }
    }
    if line.runs.is_empty() {
        return;
    }
    let baseline = PAGE_HEIGHT - top - line.baseline;
    operations.push(Operation::new("BT", vec![]));
    for run in &line.runs {
        text(
            operations,
            run.font,
            run.size,
            run.color,
            (MARGIN + run.x, baseline),
            run.text.clone(),
        );
    }
    operations.push(Operation::new("ET", vec![]));
}

/// The page's footer: the document's title on the left, the page and the
/// count on the right, in the bottom margin.
fn footer(operations: &mut Vec<Operation>, title: &str, page: usize, count: usize) {
    let baseline = MARGIN * 0.6;
    let number = encode(&format!("{page} / {count}"));
    let number_width = Font::Regular.width(&number, FOOTER_SIZE);
    let mut title = encode(title);
    let room = CONTENT_WIDTH - number_width - 24.0;
    // The longest prefix that fits: a title as long as a document's text is
    // cut without measuring what is left of it at each byte taken off.
    let fits = (1..=title.len())
        .take_while(|&end| Font::Regular.width(&title[..end], FOOTER_SIZE) <= room)
        .count();
    title.truncate(fits);
    operations.push(Operation::new("BT", vec![]));
    text(
        operations,
        Font::Regular,
        FOOTER_SIZE,
        MUTED,
        (MARGIN, baseline),
        title,
    );
    text(
        operations,
        Font::Regular,
        FOOTER_SIZE,
        MUTED,
        (MARGIN + CONTENT_WIDTH - number_width, baseline),
        number,
    );
    operations.push(Operation::new("ET", vec![]));
}

/// Shows `bytes` in `font` at `size`, its baseline starting at `at`.
fn text(
    operations: &mut Vec<Operation>,
    font: Font,
    size: f32,
    color: Rgb,
    at: (f32, f32),
    bytes: Vec<u8>,
) {
    operations.push(Operation::new(
        "Tf",
        vec![
            Object::Name(font.resource().as_bytes().to_vec()),
            size.into(),
        ],
    ));
    operations.push(color_operation("rg", color));
    operations.push(Operation::new(
        "Tm",
        vec![
            1.into(),
            0.into(),
            0.into(),
            1.into(),
            at.0.into(),
            at.1.into(),
        ],
    ));
    operations.push(Operation::new(
        "Tj",
        vec![Object::String(bytes, StringFormat::Literal)],
    ));
}

/// Fills a rectangle with `color`.
fn rectangle(operations: &mut Vec<Operation>, color: Rgb, x: f32, y: f32, width: f32, height: f32) {
    operations.push(color_operation("rg", color));
    operations.push(Operation::new(
        "re",
        vec![x.into(), y.into(), width.into(), height.into()],
    ));
    operations.push(Operation::new("f", vec![]));
}

/// The operation that sets a colour, each channel from 0 to 1.
fn color_operation(operator: &str, color: Rgb) -> Operation {
    Operation::new(
        operator,
        color
            .iter()
            .map(|&channel| Object::from(f32::from(channel) / 255.0))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::{CONTENT_WIDTH, Document, FOOTER_SIZE, Font, footer, render};
    use jarvis_protocol::Lang;

    use crate::document::{Callout, CodeExample, Part, Tone};

    fn document() -> Document {
        Document {
            kind: "Fiche de révision".to_owned(),
            title: "Les pointeurs en C".to_owned(),
            course: Some("TP 2".to_owned()),
            language: Lang::Fr,
            parts: vec![
                Part::Callout(Callout {
                    tone: Tone::Key,
                    title: "À retenir".to_owned(),
                    items: vec!["Un pointeur garde une adresse.".to_owned()],
                }),
                Part::Heading("Declarer un pointeur".to_owned()),
                Part::Code(CodeExample {
                    language: Some("c".to_owned()),
                    code: "int x = 42;\nint *p = &x;".to_owned(),
                    caption: None,
                }),
            ],
        }
    }

    #[test]
    fn the_pdf_holds_one_page_per_page_of_the_layout_and_its_text() {
        let bytes = render(&document()).expect("the PDF renders");
        assert!(bytes.starts_with(b"%PDF-1.5"));
        let pdf = lopdf::Document::load_mem(&bytes).expect("the PDF loads");
        assert_eq!(pdf.get_pages().len(), 1);
        let text = pdf.extract_text(&[1]).expect("the text extracts");
        for expected in ["Les pointeurs en C", "Declarer un pointeur", "int *p = &x;"] {
            assert!(text.contains(expected), "{expected:?} in {text:?}");
        }
    }

    #[test]
    fn a_footer_cuts_a_very_long_title_to_the_room_beside_the_number() {
        let mut operations = Vec::new();
        footer(&mut operations, &"x".repeat(32 * 1024), 1, 1);
        let shown: Vec<&[u8]> = operations
            .iter()
            .filter(|operation| operation.operator == "Tj")
            .filter_map(|operation| operation.operands[0].as_str().ok())
            .collect();
        let [title, number] = shown[..] else {
            panic!("a title and a number, {shown:?}");
        };
        assert!(title.starts_with(b"x"));
        let width = |text| Font::Regular.width(text, FOOTER_SIZE);
        assert!(
            width(title) + width(number) <= CONTENT_WIDTH,
            "{}",
            title.len()
        );
    }

    #[test]
    fn a_long_document_takes_several_numbered_pages() {
        let mut long = document();
        for index in 0..60 {
            long.parts.push(Part::Text(format!("Paragraphe {index}.")));
        }
        let bytes = render(&long).expect("the PDF renders");
        let pdf = lopdf::Document::load_mem(&bytes).expect("the PDF loads");
        let count = pdf.get_pages().len();
        assert!(count > 1, "{count}");
        let text = pdf
            .extract_text(&[u32::try_from(count).expect("a few pages")])
            .expect("the text extracts");
        assert!(text.contains(&format!("{count} / {count}")), "{text:?}");
    }
}
