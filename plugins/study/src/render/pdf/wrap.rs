//! Text broken into lines: a paragraph's words to the frame's width, a code
//! line every few columns, each piece in its font and colour.

use crate::document::inline;
use crate::render::code::Token;
use crate::render::pdf::font::{Font, encode};
use crate::render::pdf::style::{
    ACCENT, CODE, CODE_COLUMNS, MUTED, Piece, Rgb, Run, SUCCESS, TEXT, WARNING,
};

/// `text`'s pieces: plain in Helvetica, code between backticks in Courier.
pub(super) fn rich(text: &str, color: Rgb) -> Vec<Piece<'_>> {
    inline(text)
        .into_iter()
        .map(|(code, piece)| {
            let font = if code { Font::Mono } else { Font::Regular };
            (font, color, piece)
        })
        .collect()
}

/// One word of a paragraph, encoded.
struct Word {
    font: Font,
    color: Rgb,
    text: Vec<u8>,
    /// Whether a space comes before it.
    spaced: bool,
}

/// The words of `pieces`, a space carried from one piece to the next.
fn words(pieces: &[Piece<'_>]) -> Vec<Word> {
    let mut words = Vec::new();
    let mut spaced = false;
    for &(font, color, text) in pieces {
        for (index, part) in text.split([' ', '\n', '\t']).enumerate() {
            if index > 0 {
                spaced = true;
            }
            if !part.is_empty() {
                words.push(Word {
                    font,
                    color,
                    text: encode(part),
                    spaced,
                });
                spaced = false;
            }
        }
    }
    words
}

/// `pieces` broken into lines of at most `width` points at `size`: a word
/// wider than a line is cut where it overflows.
pub(super) fn wrap(pieces: &[Piece<'_>], size: f32, width: f32) -> Vec<Vec<Run>> {
    let mut lines: Vec<Vec<Run>> = Vec::new();
    let mut current: Vec<Run> = Vec::new();
    let mut x = 0.0;
    for word in words(pieces) {
        let mut text = word.text;
        loop {
            let space = if word.spaced && !current.is_empty() {
                word.font.width(b" ", size)
            } else {
                0.0
            };
            let fits = word.font.width(&text, size);
            if x + space + fits <= width {
                push(&mut current, word.font, word.color, size, x, space, text);
                x += space + fits;
                break;
            }
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
                x = 0.0;
                continue;
            }
            // Alone and still too wide: cut it where it overflows, one
            // character at least.
            let cut = (1..=text.len())
                .take_while(|&end| word.font.width(&text[..end], size) <= width)
                .last()
                .unwrap_or(1);
            let rest = text.split_off(cut);
            // The run keeps this buffer: not the room of the whole word.
            text.shrink_to_fit();
            push(&mut current, word.font, word.color, size, 0.0, 0.0, text);
            lines.push(std::mem::take(&mut current));
            x = 0.0;
            if rest.is_empty() {
                break;
            }
            text = rest;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Appends `text` to the line, merged into the last run when it has the same
/// font and colour.
fn push(line: &mut Vec<Run>, font: Font, color: Rgb, size: f32, x: f32, space: f32, text: Vec<u8>) {
    match line.last_mut() {
        Some(last) if last.font == font && last.color == color => {
            if space > 0.0 {
                last.text.push(b' ');
            }
            last.text.extend(text);
        }
        _ => line.push(Run {
            font,
            size,
            color,
            x: x + space,
            text,
        }),
    }
}

/// The colour of a code token.
const fn token_color(token: Token) -> Rgb {
    match token {
        Token::Plain => TEXT,
        Token::Keyword => ACCENT,
        Token::Literal => SUCCESS,
        Token::Comment => MUTED,
        Token::Number => WARNING,
    }
}

/// One code line's runs, cut every [`CODE_COLUMNS`] characters; a cut line
/// goes on two columns further right.
pub(super) fn code_lines(tokens: &[(Token, String)]) -> Vec<Vec<Run>> {
    let column = Font::Mono.width(b" ", CODE.0);
    let mut lines: Vec<Vec<Run>> = vec![Vec::new()];
    let mut used = 0;
    for (token, text) in tokens {
        let mut bytes = encode(text);
        while !bytes.is_empty() {
            let limit = if lines.len() > 1 {
                CODE_COLUMNS - 2
            } else {
                CODE_COLUMNS
            };
            if used >= limit {
                lines.push(Vec::new());
                used = 0;
                continue;
            }
            let take = bytes.len().min(limit - used);
            let rest = bytes.split_off(take);
            let start = if lines.len() > 1 { used + 2 } else { used };
            let x = column * columns(start);
            if let Some(current) = lines.last_mut() {
                current.push(Run {
                    font: Font::Mono,
                    size: CODE.0,
                    color: token_color(*token),
                    x,
                    text: bytes,
                });
            }
            used += take;
            bytes = rest;
        }
    }
    lines
}

/// A column count as a factor of the column's width.
fn columns(count: usize) -> f32 {
    // A code line has at most `CODE_COLUMNS` columns.
    f32::from(u16::try_from(count).unwrap_or(u16::MAX))
}

#[cfg(test)]
mod tests {
    use super::{CODE, CODE_COLUMNS, Font, TEXT, Token, code_lines, rich, wrap};
    use crate::render::pdf::style::{BODY, CONTENT_WIDTH, PADDING};

    #[test]
    fn a_paragraph_breaks_at_the_width_and_keeps_its_words() {
        let text = "un pointeur garde l adresse d une variable ".repeat(12);
        let lines = wrap(&[(Font::Regular, TEXT, &text)], BODY.0, CONTENT_WIDTH);
        assert!(lines.len() > 2, "{}", lines.len());
        for runs in &lines {
            let last = runs.last().expect("a run");
            let right = last.x + last.font.width(&last.text, BODY.0);
            assert!(right <= CONTENT_WIDTH + 0.01, "{right}");
        }
        let joined: Vec<String> = lines
            .iter()
            .flatten()
            .map(|run| String::from_utf8_lossy(&run.text).into_owned())
            .collect();
        assert_eq!(joined.join(" "), text.trim_end());
    }

    #[test]
    fn code_between_backticks_takes_the_code_font() {
        let lines = wrap(&rich("le type `int *` ici", TEXT), BODY.0, CONTENT_WIDTH);
        let fonts: Vec<(Font, String)> = lines[0]
            .iter()
            .map(|run| (run.font, String::from_utf8_lossy(&run.text).into_owned()))
            .collect();
        assert_eq!(
            fonts,
            [
                (Font::Regular, "le type".to_owned()),
                (Font::Mono, "int *".to_owned()),
                (Font::Regular, "ici".to_owned()),
            ]
        );
    }

    #[test]
    fn a_word_wider_than_the_line_is_cut() {
        let word = "x".repeat(200);
        let lines = wrap(&[(Font::Regular, TEXT, &word)], BODY.0, 100.0);
        let total: usize = lines.iter().flatten().map(|run| run.text.len()).sum();
        assert_eq!(total, 200);
        assert!(lines.len() > 1);
    }

    #[test]
    fn a_long_code_line_wraps_at_the_columns() {
        let tokens = vec![(Token::Plain, "a".repeat(CODE_COLUMNS + 10))];
        let lines = code_lines(&tokens);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0][0].text.len(), CODE_COLUMNS);
        assert_eq!(lines[1][0].text.len(), 10);
        let inner = CONTENT_WIDTH - 2.0 * PADDING;
        assert!(Font::Mono.width(&lines[0][0].text, CODE.0) <= inner);
    }
}
