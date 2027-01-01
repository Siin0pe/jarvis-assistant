//! One passage of a text file replaced, the rest left as it is: a model never
//! has to write a whole file again to change a word of it.

use std::path::Path;

use super::{Current, save};
use crate::bin::{self, Recycled};
use crate::error::FilesError;
use crate::path::{TEXT_MAX_BYTES, absolute, found};

/// Replaces the passage `old` of the file by `new` and returns the unified
/// diff of the change. The passage must be in the file once: nothing is
/// guessed. Line breaks are compared and written as the file has them. The
/// previous version goes to the recycle bin, as in [`write`](super::write).
///
/// # Errors
///
/// The path is refused, the passage is empty, absent or there more than once,
/// the recycle bin does not keep the previous version (the file is then left
/// as it was), or the system fails.
pub fn edit(path: &str, old: &str, new: &str) -> Result<String, FilesError> {
    edit_keeping(path, old, new, bin::recycle)
}

/// [`edit`], the previous version given to `recycle`.
pub(super) fn edit_keeping(
    path: &str,
    old: &str,
    new: &str,
    recycle: impl FnOnce(&Path) -> Result<Recycled, FilesError>,
) -> Result<String, FilesError> {
    let target = absolute(path)?;
    if old.is_empty() {
        return Err(FilesError::Empty("the passage to replace"));
    }
    let current = Current::of(target, &found(target)?)?;
    let content = replaced(&current.text, old, new).map_err(|times| match times {
        Times::None => FilesError::NoPassage(target.to_owned()),
        Times::Several => FilesError::ManyPassages(target.to_owned()),
    })?;
    if content.len() as u64 > TEXT_MAX_BYTES {
        return Err(FilesError::TooLarge {
            path: target.to_owned(),
            max: TEXT_MAX_BYTES,
        });
    }
    save(target, Some(current), &content, recycle)
}

/// How many times a passage is in a text, when it is not once.
#[derive(Debug, PartialEq, Eq)]
enum Times {
    None,
    Several,
}

/// `text` with its only `old` replaced by `new`.
fn replaced(text: &str, old: &str, new: &str) -> Result<String, Times> {
    // A model writes `\n` for a file of Windows too.
    let windows = text.contains("\r\n");
    let as_the_file = |passage: &str| {
        if windows {
            passage.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            passage.to_owned()
        }
    };
    let old = as_the_file(old);
    let (before, after) = text.split_once(&old).ok_or(Times::None)?;
    // From the end too: two places may overlap.
    if text.rfind(&old) != Some(before.len()) {
        return Err(Times::Several);
    }
    Ok([before, &as_the_file(new), after].concat())
}

#[cfg(test)]
mod tests {
    use super::{Times, replaced};

    #[test]
    fn the_only_passage_is_replaced_and_the_rest_stays() {
        for (text, old, new, expected) in [
            ("one two three", "two", "2", Ok("one 2 three")),
            ("one two three", " two", "", Ok("one three")),
            ("é à ü", "à", "a", Ok("é a ü")),
            ("one", "One", "1", Err(Times::None)),
            ("one one", "one", "1", Err(Times::Several)),
            // Two places that overlap.
            ("aaa", "aa", "b", Err(Times::Several)),
        ] {
            assert_eq!(
                replaced(text, old, new),
                expected.map(str::to_owned),
                "{text:?}"
            );
        }
    }

    #[test]
    fn line_breaks_are_those_of_the_file() {
        let windows = "a\r\nb\r\nc\r\n";
        for old in ["a\nb", "a\r\nb"] {
            assert_eq!(
                replaced(windows, old, "x\ny\nz"),
                Ok("x\r\ny\r\nz\r\nc\r\n".to_owned()),
                "{old:?}"
            );
        }
        assert_eq!(replaced("a\nb\n", "a\nb", "x"), Ok("x\n".to_owned()));
    }
}
