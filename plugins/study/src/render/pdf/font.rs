//! The PDF's fonts: three of the standard fonts every PDF reader has
//! (ISO 32000-1 §9.6.2.2), so the file embeds none, with their character
//! widths and the `WinAnsiEncoding` they are written in (Annex D).

/// A font of the PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Font {
    /// Helvetica: the text.
    Regular,
    /// Helvetica-Bold: the titles, headings and terms.
    Bold,
    /// Courier: the code.
    Mono,
}

impl Font {
    /// Every font, in the order of their resource names.
    pub(super) const ALL: [Self; 3] = [Self::Regular, Self::Bold, Self::Mono];

    /// The font's resource name in the page's content.
    pub(super) const fn resource(self) -> &'static str {
        match self {
            Self::Regular => "F1",
            Self::Bold => "F2",
            Self::Mono => "F3",
        }
    }

    /// The font's `BaseFont` name, which the reader maps to its own copy.
    pub(super) const fn base_name(self) -> &'static str {
        match self {
            Self::Regular => "Helvetica",
            Self::Bold => "Helvetica-Bold",
            Self::Mono => "Courier",
        }
    }

    /// The width of `text`, encoded, at `size` points.
    pub(super) fn width(self, text: &[u8], size: f32) -> f32 {
        let units: u32 = text.iter().map(|&byte| u32::from(self.units(byte))).sum();
        // A line is a few hundred characters at most: its width in
        // thousandths of an em is far below f32's exact integers.
        #[expect(
            clippy::cast_precision_loss,
            reason = "a line's width in font units stays far below 2^24"
        )]
        let units = units as f32;
        units * size / 1000.0
    }

    /// The width of one encoded character, in thousandths of an em.
    fn units(self, byte: u8) -> u16 {
        match self {
            Self::Mono => COURIER_WIDTH,
            Self::Regular => table(&HELVETICA, byte),
            Self::Bold => table(&HELVETICA_BOLD, byte),
        }
    }
}

/// A width from a table that starts at the space, 32.
fn table(widths: &[u16; 224], byte: u8) -> u16 {
    byte.checked_sub(32)
        .and_then(|index| widths.get(usize::from(index)))
        .copied()
        .unwrap_or(0)
}

/// `text` in `WinAnsiEncoding`: Latin-1 and the characters of Windows-1252's
/// 0x80–0x9F range; a few signs a course uses are spelled with ASCII, and any
/// other character is a question mark.
pub(super) fn encode(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len());
    for c in text.chars() {
        match c {
            ' '..='~' | '\u{a0}'..='\u{ff}' => {
                // Both ranges are one byte in WinAnsiEncoding, at their own
                // code point.
                bytes.push(u8::try_from(u32::from(c)).unwrap_or(b'?'));
            }
            '\t' => bytes.extend_from_slice(b"    "),
            '\u{202f}' | '\u{2009}' | '\u{2007}' => bytes.push(0xa0),
            '\u{2011}' | '\u{2010}' | '\u{2212}' => bytes.push(b'-'),
            '\u{2192}' | '\u{27f6}' => bytes.extend_from_slice(b"->"),
            '\u{2190}' | '\u{27f5}' => bytes.extend_from_slice(b"<-"),
            '\u{21d2}' => bytes.extend_from_slice(b"=>"),
            '\u{21d4}' | '\u{2194}' => bytes.extend_from_slice(b"<->"),
            '\u{2264}' => bytes.extend_from_slice(b"<="),
            '\u{2265}' => bytes.extend_from_slice(b">="),
            '\u{2260}' => bytes.extend_from_slice(b"!="),
            '\u{2248}' => bytes.push(b'~'),
            _ => bytes.push(windows_1252(c).unwrap_or(b'?')),
        }
    }
    bytes
}

/// The byte of a character of Windows-1252's 0x80–0x9F range.
fn windows_1252(c: char) -> Option<u8> {
    Some(match c {
        '€' => 0x80,
        '‚' => 0x82,
        'ƒ' => 0x83,
        '„' => 0x84,
        '…' => 0x85,
        '†' => 0x86,
        '‡' => 0x87,
        'ˆ' => 0x88,
        '‰' => 0x89,
        'Š' => 0x8a,
        '‹' => 0x8b,
        'Œ' => 0x8c,
        'Ž' => 0x8e,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '˜' => 0x98,
        '™' => 0x99,
        'š' => 0x9a,
        '›' => 0x9b,
        'œ' => 0x9c,
        'ž' => 0x9e,
        'Ÿ' => 0x9f,
        _ => return None,
    })
}

/// Courier's width: every character is 600 thousandths of an em.
const COURIER_WIDTH: u16 = 600;

/// Helvetica's widths in `WinAnsiEncoding`, from the space (32) to 255, in
/// thousandths of an em: Adobe's font metrics of the standard fonts
/// (`Helvetica.afm`, as Apache `pdfbox` ships it), each glyph at the code `WinAnsiEncoding` gives
/// it.
const HELVETICA: [u16; 224] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, //
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, //
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, //
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, //
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, //
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584, 350, //
    556, 350, 222, 556, 333, 1000, 556, 556, 333, 1000, 667, 333, 1000, 350, 611, 350, //
    350, 222, 222, 333, 333, 350, 556, 1000, 333, 1000, 500, 333, 944, 350, 500, 667, //
    278, 333, 556, 556, 556, 556, 260, 556, 333, 737, 370, 556, 584, 333, 737, 333, //
    400, 584, 333, 333, 333, 556, 537, 278, 333, 333, 365, 556, 834, 834, 834, 611, //
    667, 667, 667, 667, 667, 667, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278, //
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611, //
    556, 556, 556, 556, 556, 556, 889, 500, 556, 556, 556, 556, 278, 278, 278, 278, //
    556, 556, 556, 556, 556, 556, 556, 584, 611, 556, 556, 556, 556, 500, 556, 500, //
];

/// Helvetica-Bold's widths, the same way (`Helvetica-Bold.afm`).
const HELVETICA_BOLD: [u16; 224] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, //
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, //
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778, //
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, //
    333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, //
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584, 350, //
    556, 350, 278, 556, 500, 1000, 556, 556, 333, 1000, 667, 333, 1000, 350, 611, 350, //
    350, 278, 278, 500, 500, 350, 556, 1000, 333, 1000, 556, 333, 944, 350, 500, 667, //
    278, 333, 556, 556, 556, 556, 280, 556, 333, 737, 370, 556, 584, 333, 737, 333, //
    400, 584, 333, 333, 333, 611, 556, 278, 333, 333, 365, 556, 834, 834, 834, 611, //
    722, 722, 722, 722, 722, 722, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278, //
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611, //
    556, 556, 556, 556, 556, 556, 889, 556, 556, 556, 556, 556, 278, 278, 278, 278, //
    611, 611, 611, 611, 611, 611, 611, 584, 611, 611, 611, 611, 611, 556, 611, 556, //
];

#[cfg(test)]
mod tests {
    use super::{Font, encode};

    #[test]
    fn french_text_is_one_byte_per_character() {
        assert_eq!(encode("é à ç « »"), b"\xe9 \xe0 \xe7 \xab \xbb");
        assert_eq!(encode("œuvre — 10 €"), b"\x9cuvre \x97 10 \x80");
        assert_eq!(encode("p → x ≤ 3"), b"p -> x <= 3");
        assert_eq!(encode("漢"), b"?");
    }

    #[test]
    fn the_widths_are_the_fonts_metrics() {
        // `Helvetica.afm`: space 278, A 667, é 556; Bold: A 722; Courier 600.
        assert!((Font::Regular.width(b" ", 1000.0) - 278.0).abs() < 0.01);
        assert!((Font::Regular.width(b"A\xe9", 10.0) - 12.23).abs() < 0.01);
        assert!((Font::Bold.width(b"A", 10.0) - 7.22).abs() < 0.01);
        assert!((Font::Mono.width(b"abc", 10.0) - 18.0).abs() < 0.01);
    }
}
