//! A long text given in parts, so that each one reaches the model whole.
//!
//! The core cuts a tool's result to half of what the conversation may take
//! (`agent::prompt::bound`): a text returned in one piece would lose its end.

use std::ops::Range;

use crate::error::FilesError;

/// The largest part of a text: 12 KiB, proposed (ADR-0126). With the
/// standard context of 32,768 tokens and as many tools as it may hold, the
/// core gives one result about 13,000 bytes: this one and its note fit.
pub const PART_MAX_BYTES: usize = 12 * 1024;

/// Part `number` of `text`, counted from 1, after a note that says which one
/// it is and how to read on. A text that fits in one part is given as it is.
///
/// # Errors
///
/// [`FilesError::NoPart`] when the text has no such part.
pub(crate) fn part(text: String, number: usize) -> Result<String, FilesError> {
    let parts = cut(&text);
    let count = parts.len();
    let wanted = number
        .checked_sub(1)
        .and_then(|index| parts.get(index))
        .ok_or(FilesError::NoPart { number, count })?;
    if count == 1 {
        return Ok(text);
    }
    let next = if number == count {
        "It is the last one.".to_owned()
    } else {
        format!(
            "To read on, call files.read again with \"part\": {}.",
            number.saturating_add(1)
        )
    };
    let body = text.get(wanted.clone()).unwrap_or_default();
    Ok(format!(
        "[Part {number} of {count} of a long file, not the whole file. {next} Say which parts \
         your answer comes from, and never write the file back from its parts.]\n{body}"
    ))
}

/// Where each part of `text` is: at most [`PART_MAX_BYTES`], ended after a
/// line when one ends in its second half, and never inside a character. One
/// part at least, empty for an empty text.
fn cut(text: &str) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let mut start = 0;
    while text.len() - start > PART_MAX_BYTES {
        let most = text.floor_char_boundary(start + PART_MAX_BYTES);
        let line = text[start..most].rfind('\n').map(|at| start + at + 1);
        let end = line
            .filter(|end| end - start > PART_MAX_BYTES / 2)
            .unwrap_or(most);
        parts.push(start..end);
        start = end;
    }
    parts.push(start..text.len());
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part without its note.
    fn body(part: &str) -> &str {
        part.split_once("]\n").expect("a note").1
    }

    #[test]
    fn a_text_that_fits_is_given_as_it_is() {
        for text in [String::new(), "a".repeat(PART_MAX_BYTES)] {
            assert_eq!(part(text.clone(), 1).expect("the text"), text);
        }
    }

    #[test]
    fn the_parts_put_together_are_the_text_whatever_its_lines_and_characters() {
        let lines = (0..4_000)
            .map(|n| format!("ligne n° {n}\n"))
            .collect::<Vec<_>>()
            .concat();
        for text in [lines, "é".repeat(20_000), "🙂a".repeat(9_000)] {
            let count = cut(&text).len();
            assert!(count > 1);
            let read: String = (1..=count)
                .map(|number| {
                    let part = part(text.clone(), number).expect("a part");
                    assert!(body(&part).len() <= PART_MAX_BYTES);
                    assert!(part.starts_with(&format!("[Part {number} of {count} ")));
                    body(&part).to_owned()
                })
                .collect();
            assert!(read == text, "a part lost or repeated some text");
        }
    }

    #[test]
    fn a_part_ends_after_a_line_and_tells_the_next_one() {
        let text = "une ligne\n".repeat(2_000);
        let first = part(text.clone(), 1).expect("a part");
        assert!(first.ends_with("une ligne\n"));
        assert!(first.contains("\"part\": 2"), "{}", &first[..200]);
        let last = part(text, 2).expect("a part");
        assert!(last.contains("the last one"), "{}", &last[..200]);
        assert!(!last.contains("read on"), "{}", &last[..200]);
    }

    #[test]
    fn a_part_that_does_not_exist_says_how_many_there_are() {
        let text = "a".repeat(PART_MAX_BYTES + 1);
        for number in [0, 3] {
            let refused = part(text.clone(), number).expect_err("no such part");
            assert_eq!(
                refused.to_string(),
                format!("there is no part {number}: the file has 2, from 1 to 2")
            );
        }
    }
}
