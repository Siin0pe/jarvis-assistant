//! The PDF's layout: the document's parts as lines of text runs, broken to
//! the page's width with the fonts' widths, then shared out over A4 pages.
//!
//! It draws the HTML template's design with the means of a PDF page: the
//! same colours, framed boxes as filled lines with a bar on their left, and
//! code on a tinted block.

use crate::document::{Callout, CodeExample, Document, Part, Tone};
use crate::render::pdf::font::Font;
use crate::render::pdf::style::{
    ACCENT, BAR, BODY, CODE, CONTENT_WIDTH, FOOTER_ROOM, Fill, INDENT, KEY, Line, MARGIN, MUTED,
    PADDING, PAGE_HEIGHT, Page, Piece, RAISED, Run, SOFT, SUCCESS, TEXT, WARNING,
    WARNING_BACKGROUND,
};
use crate::render::pdf::wrap::{code_lines, rich, wrap};

/// The lines of `document`, in reading order.
pub(super) fn lines(document: &Document) -> Vec<Line> {
    let mut flow = Flow::default();
    flow.header(document);
    for part in &document.parts {
        flow.part(part);
    }
    flow.lines
}

/// The lines shared out over pages: a page ends before a line that does not
/// fit, a heading stays with what follows it, and the space at the top of a
/// page is dropped.
pub(super) fn paginate(lines: &[Line]) -> Vec<Page> {
    let bottom = PAGE_HEIGHT - MARGIN - FOOTER_ROOM;
    let mut pages: Vec<Page> = vec![Vec::new()];
    let mut top = MARGIN;
    for (index, line) in lines.iter().enumerate() {
        let needed: f32 = lines[index..]
            .iter()
            .scan(true, |going, line| {
                let take = *going;
                *going = line.keep_with_next;
                take.then_some(line.height)
            })
            .sum();
        let page_empty = pages.last().is_none_or(Vec::is_empty);
        if !page_empty && top + needed > bottom {
            pages.push(Vec::new());
            top = MARGIN;
        }
        let at_top = pages.last().is_none_or(Vec::is_empty);
        if at_top && line.runs.is_empty() && line.fill.is_none() {
            continue;
        }
        if let Some(page) = pages.last_mut() {
            page.push((top, line.clone()));
        }
        top += line.height;
    }
    pages
}

/// The lines laid out so far.
#[derive(Debug, Default)]
struct Flow {
    lines: Vec<Line>,
}

impl Flow {
    /// The kind, the title, the course and the rule under them.
    fn header(&mut self, document: &Document) {
        self.paragraph(
            &[(Font::Bold, ACCENT, document.kind.as_str())],
            (10.0, 14.0),
            Frame::NONE,
        );
        self.paragraph(
            &[(Font::Bold, TEXT, document.title.as_str())],
            (22.0, 27.0),
            Frame::NONE,
        );
        if let Some(course) = &document.course {
            self.space(2.0, None, false);
            self.paragraph(
                &[(Font::Regular, MUTED, course.as_str())],
                (11.0, 15.0),
                Frame::NONE,
            );
        }
        self.space(10.0, None, false);
        self.space(
            1.5,
            Some(Fill {
                color: ACCENT,
                bar: None,
            }),
            false,
        );
        self.space(14.0, None, false);
    }

    /// One part of the document.
    fn part(&mut self, part: &Part) {
        match part {
            Part::Heading(text) => {
                self.space(12.0, None, true);
                self.keep_paragraph(&[(Font::Bold, ACCENT, text.as_str())], (14.0, 19.0));
                self.space(3.0, None, true);
            }
            Part::Subheading(text) => {
                self.space(8.0, None, true);
                self.keep_paragraph(&[(Font::Bold, SOFT, text.as_str())], (11.5, 16.0));
                self.space(2.0, None, true);
            }
            Part::Text(text) => {
                self.paragraph(&rich(text, TEXT), BODY, Frame::NONE);
                self.space(4.0, None, false);
            }
            Part::Source(text) => {
                self.paragraph(
                    &[(Font::Regular, MUTED, text.as_str())],
                    (9.0, 13.0),
                    Frame::NONE,
                );
                self.space(4.0, None, false);
            }
            Part::Bullets(items) => {
                for item in items {
                    self.bullet(&rich(item, TEXT), Frame::NONE);
                }
                self.space(4.0, None, false);
            }
            Part::Definitions(definitions) => {
                for definition in definitions {
                    let mut pieces = vec![
                        (Font::Bold, TEXT, definition.term.as_str()),
                        (Font::Regular, TEXT, " : "),
                    ];
                    pieces.extend(rich(&definition.meaning, TEXT));
                    self.bullet(&pieces, Frame::NONE);
                }
                self.space(4.0, None, false);
            }
            Part::Code(example) => self.code(example),
            Part::Callout(callout) => self.callout(callout),
        }
    }

    /// A framed box: its title, then its points.
    fn callout(&mut self, callout: &Callout) {
        let (background, bar) = match callout.tone {
            Tone::Key => (KEY, ACCENT),
            Tone::Warning => (WARNING_BACKGROUND, WARNING),
            Tone::Summary => (RAISED, SUCCESS),
        };
        let fill = Fill {
            color: background,
            bar: Some(bar),
        };
        let frame = Frame {
            fill: Some(fill),
            left: BAR + PADDING,
            right: PADDING,
        };
        self.space(6.0, None, false);
        self.space(PADDING, Some(fill), true);
        self.lines.extend(
            wrap(
                &[(Font::Bold, bar, callout.title.as_str())],
                BODY.0,
                frame.width(),
            )
            .into_iter()
            .map(|runs| line(runs, BODY, frame, true)),
        );
        match callout.items.as_slice() {
            [only] => self.paragraph(&rich(only, TEXT), BODY, frame),
            items => {
                for item in items {
                    self.bullet(&rich(item, TEXT), frame);
                }
            }
        }
        self.space(PADDING, Some(fill), false);
        self.space(8.0, None, false);
    }

    /// A code block: its lines on a tinted band, wrapped at
    /// [`CODE_COLUMNS`] characters, then its caption.
    fn code(&mut self, example: &CodeExample) {
        let fill = Fill {
            color: RAISED,
            bar: None,
        };
        let frame = Frame {
            fill: Some(fill),
            left: PADDING,
            right: PADDING,
        };
        self.space(4.0, None, false);
        self.space(PADDING * 0.8, Some(fill), false);
        for code_line in example.code.lines() {
            let code_line = code_line.trim_end_matches('\r').replace('\t', "    ");
            for runs in code_lines(&code_line) {
                self.lines.push(line(runs, CODE, frame, false));
            }
        }
        self.space(PADDING * 0.8, Some(fill), false);
        if let Some(caption) = &example.caption {
            self.space(3.0, None, false);
            self.paragraph(&rich(caption, MUTED), (9.0, 13.0), Frame::NONE);
        }
        self.space(6.0, None, false);
    }

    /// A paragraph, broken to the frame's width.
    fn paragraph(&mut self, pieces: &[Piece<'_>], style: (f32, f32), frame: Frame) {
        self.lines.extend(
            wrap(pieces, style.0, frame.width())
                .into_iter()
                .map(|runs| line(runs, style, frame, false)),
        );
    }

    /// A paragraph that stays with the line after it: a heading.
    fn keep_paragraph(&mut self, pieces: &[Piece<'_>], style: (f32, f32)) {
        self.lines.extend(
            wrap(pieces, style.0, CONTENT_WIDTH)
                .into_iter()
                .map(|runs| line(runs, style, Frame::NONE, true)),
        );
    }

    /// A list item: a bullet, then its text indented.
    fn bullet(&mut self, pieces: &[Piece<'_>], frame: Frame) {
        let indented = Frame {
            left: frame.left + INDENT,
            ..frame
        };
        let mut wrapped = wrap(pieces, BODY.0, indented.width());
        if let Some(first) = wrapped.first_mut() {
            first.insert(
                0,
                Run {
                    font: Font::Regular,
                    size: BODY.0,
                    color: ACCENT,
                    x: -INDENT + 3.0,
                    text: vec![0x95],
                },
            );
        }
        self.lines.extend(
            wrapped
                .into_iter()
                .map(|runs| line(runs, BODY, indented, false)),
        );
    }

    /// An empty line of `height`, filled or not.
    fn space(&mut self, height: f32, fill: Option<Fill>, keep_with_next: bool) {
        self.lines.push(Line {
            height,
            baseline: 0.0,
            runs: Vec::new(),
            fill,
            keep_with_next,
        });
    }
}

/// Where a paragraph sits across the content width, and its background.
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// The band behind its lines.
    fill: Option<Fill>,
    /// Its text's distance from the left margin.
    left: f32,
    /// Its text's distance from the right margin.
    right: f32,
}

impl Frame {
    /// A paragraph on the page itself.
    const NONE: Self = Self {
        fill: None,
        left: 0.0,
        right: 0.0,
    };

    /// The width its text takes.
    fn width(self) -> f32 {
        CONTENT_WIDTH - self.left - self.right
    }
}

/// A line of `runs`, moved to the frame's left edge.
fn line(runs: Vec<Run>, style: (f32, f32), frame: Frame, keep_with_next: bool) -> Line {
    let (size, height) = style;
    Line {
        height,
        // Helvetica's ascender is 718 thousandths of an em: the text's
        // middle sits on the line's middle.
        baseline: (height - size) / 2.0 + size * 0.78,
        runs: runs
            .into_iter()
            .map(|run| Run {
                x: run.x + frame.left,
                ..run
            })
            .collect(),
        fill: frame.fill,
        keep_with_next,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Callout, CodeExample, Document, FOOTER_ROOM, Font, Line, MARGIN, PAGE_HEIGHT, Part, Tone,
        WARNING, lines, paginate,
    };
    use crate::document::Language;
    use crate::render::pdf::font::encode;
    use crate::render::pdf::style::CODE;

    fn document(parts: Vec<Part>) -> Document {
        Document {
            kind: "Fiche de révision".to_owned(),
            title: "Les pointeurs".to_owned(),
            course: None,
            language: Language::Fr,
            parts,
        }
    }

    fn text_of(lines: &[Line]) -> Vec<Vec<u8>> {
        lines
            .iter()
            .filter(|line| !line.runs.is_empty())
            .map(|line| {
                line.runs
                    .iter()
                    .map(|run| run.text.clone())
                    .collect::<Vec<_>>()
                    .join(b"|".as_slice())
            })
            .collect()
    }

    #[test]
    fn a_box_keeps_its_band_and_its_bar() {
        let lines = lines(&document(vec![Part::Callout(Callout {
            tone: Tone::Warning,
            title: "Pièges à éviter".to_owned(),
            items: vec!["Déréférencer NULL.".to_owned(), "Oublier free.".to_owned()],
        })]));
        let filled = lines
            .iter()
            .filter(|line| line.fill.is_some_and(|fill| fill.bar == Some(WARNING)))
            .count();
        assert_eq!(filled, 5, "padding, title, two points, padding");
        let expected: Vec<Vec<u8>> = vec![
            encode("Pièges à éviter"),
            [b"\x95|".as_slice(), encode("Déréférencer NULL.").as_slice()].concat(),
            [b"\x95|".as_slice(), encode("Oublier free.").as_slice()].concat(),
        ];
        assert_eq!(text_of(&lines)[2..], expected);
    }

    #[test]
    fn a_code_block_keeps_its_lines_and_expands_tabs() {
        let lines = lines(&document(vec![Part::Code(CodeExample {
            language: Some("c".to_owned()),
            code: "int\tx = 1;\r\n\nint *p;".to_owned(),
            caption: None,
        })]));
        let code: Vec<String> = lines
            .iter()
            .filter(|line| {
                !line.runs.is_empty() && line.runs.iter().all(|run| run.font == Font::Mono)
            })
            .map(|line| {
                let bytes: Vec<u8> = line
                    .runs
                    .iter()
                    .flat_map(|run| run.text.iter().copied())
                    .collect();
                String::from_utf8_lossy(&bytes).into_owned()
            })
            .collect();
        assert_eq!(code, ["int    x = 1;", "int *p;"]);
        let band_lines = lines
            .iter()
            .filter(|line| line.fill.is_some() && (line.height - CODE.1).abs() < 0.01)
            .count();
        assert_eq!(band_lines, 3, "the blank line stays");
    }

    #[test]
    fn a_long_document_spreads_over_pages_and_a_heading_stays_with_its_text() {
        let mut parts = Vec::new();
        for index in 0..40 {
            parts.push(Part::Heading(format!("Partie {index}")));
            parts.push(Part::Text("Un paragraphe de texte assez court.".to_owned()));
        }
        let pages = paginate(&lines(&document(parts)));
        assert!(pages.len() > 1, "{}", pages.len());
        for page in &pages {
            let (top, first) = page.first().expect("a page holds a line");
            assert!((top - MARGIN).abs() < 0.01);
            assert!(!first.runs.is_empty() || first.fill.is_some());
            let (top, last) = page.last().expect("a page holds a line");
            assert!(top + last.height <= PAGE_HEIGHT - MARGIN - FOOTER_ROOM + 0.01);
            let last_text = page
                .iter()
                .rev()
                .find(|(_, line)| !line.runs.is_empty())
                .expect("a page holds text");
            assert!(
                !last_text.1.keep_with_next,
                "a heading ends no page: {:?}",
                last_text.1
            );
        }
    }
}
