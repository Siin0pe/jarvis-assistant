//! The PDF's measures and colours, and the pieces its lines are made of.

use crate::render::pdf::font::Font;

/// A colour, red, green and blue.
pub(super) type Rgb = [u8; 3];

/// A4's width in points (ISO 216: 210 mm).
pub(super) const PAGE_WIDTH: f32 = 595.28;
/// A4's height in points (ISO 216: 297 mm).
pub(super) const PAGE_HEIGHT: f32 = 841.89;
/// The page's margin: 2 cm, proposed, the HTML template's print margin
/// rounded up.
pub(super) const MARGIN: f32 = 56.69;
/// The width the text takes between the margins.
pub(super) const CONTENT_WIDTH: f32 = PAGE_WIDTH - 2.0 * MARGIN;
/// The room kept above the bottom margin for the page's footer.
pub(super) const FOOTER_ROOM: f32 = 18.0;

/// The HUD's light theme (`tokens.css`), as the HTML template uses it.
pub(super) const TEXT: Rgb = [0x0b, 0x1f, 0x29];
pub(super) const SOFT: Rgb = [0x2c, 0x48, 0x55];
pub(super) const MUTED: Rgb = [0x3f, 0x5d, 0x6b];
pub(super) const ACCENT: Rgb = [0x07, 0x5e, 0x7a];
pub(super) const RAISED: Rgb = [0xe4, 0xee, 0xf2];
pub(super) const KEY: Rgb = [0xdc, 0xf0, 0xf7];
pub(super) const WARNING: Rgb = [0x8a, 0x4a, 0x00];
pub(super) const WARNING_BACKGROUND: Rgb = [0xfb, 0xe3, 0xdf];
pub(super) const SUCCESS: Rgb = [0x0d, 0x66, 0x48];

/// The text's size and line height, in points.
pub(super) const BODY: (f32, f32) = (10.5, 15.0);
/// The code's size and line height.
pub(super) const CODE: (f32, f32) = (8.5, 12.0);
/// The inner margin of a box or a code block.
pub(super) const PADDING: f32 = 10.0;
/// The width of a box's left bar.
pub(super) const BAR: f32 = 3.0;
/// How far a list's text sits from its bullet's column.
pub(super) const INDENT: f32 = 14.0;
/// The characters of a code line before it wraps: Courier is 0.6 em wide,
/// so 87 characters at 8.5 points fit the block's inner width, with room
/// for the two columns a cut line moves right.
pub(super) const CODE_COLUMNS: usize = 87;

/// A piece of text in one font and colour, at a place on its line.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Run {
    /// Its font.
    pub(super) font: Font,
    /// Its size in points.
    pub(super) size: f32,
    /// Its colour.
    pub(super) color: Rgb,
    /// Its left edge, from the left margin.
    pub(super) x: f32,
    /// Its text, encoded for the font.
    pub(super) text: Vec<u8>,
}

/// A filled band behind a line: a box's or a code block's background.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Fill {
    /// The background's colour.
    pub(super) color: Rgb,
    /// The colour of the bar on its left, for a box.
    pub(super) bar: Option<Rgb>,
}

/// One line of the page, the full content width.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Line {
    /// Its height in points.
    pub(super) height: f32,
    /// The distance from its top to the text's baseline.
    pub(super) baseline: f32,
    /// Its text.
    pub(super) runs: Vec<Run>,
    /// The band behind it.
    pub(super) fill: Option<Fill>,
    /// Whether it stays on the same page as the line after it.
    pub(super) keep_with_next: bool,
}

/// One page: each line with its top, from the top of the page.
pub(super) type Page = Vec<(f32, Line)>;

/// A piece of a paragraph before it is broken into lines.
pub(super) type Piece<'a> = (Font, Rgb, &'a str);
