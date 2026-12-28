//! The clipboard: the user's content copied before it is used, and put back
//! when the call ends, errors and panics included.
//!
//! The copy is made of bytes this plugin owns, one block per format. It is not
//! `OleGetClipboard`'s data object: that is a live view of the clipboard, so
//! once the clipboard holds another text it serves that text, and putting it
//! back would restore nothing of the user's.

use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

use clipboard_win::{Clipboard, EnumFormats, ErrorCode, raw};
use tokio_util::sync::CancellationToken;
use winsafe::{HwKbMouse, KEYBDINPUT, SendInput, co};

use crate::error::WritingError;

/// How long the application may take to put its selection on the clipboard.
/// No number in the spec covers it.
const COPY_WAIT: Duration = Duration::from_millis(500);

/// How often the clipboard is looked at while the copy is waited for.
/// A tenth of [`COPY_WAIT`].
const COPY_POLL: Duration = Duration::from_millis(10);

/// How long the application is given to read the clipboard before the previous
/// content is put back: a synthetic paste is asynchronous, and no number in
/// the spec covers it.
const PASTE_WAIT: Duration = Duration::from_millis(500);

/// The clipboard's UTF-16 text format (`CF_UNICODETEXT`).
const UNICODE_TEXT: u32 = 13;

/// Reads the selection through the clipboard: `Ctrl+C` on the focused
/// application, with the user's clipboard saved and put back afterwards.
pub(super) fn copy_selection(cancel: &CancellationToken) -> Result<String, WritingError> {
    let guard = ClipboardGuard::save()?;
    // The counter needs no open clipboard (`None` without access to the
    // window station).
    let before = raw::seq_num();
    send_ctrl(co::VK::CHAR_C, cancel)?;
    let deadline = Instant::now() + COPY_WAIT;
    loop {
        if cancel.is_cancelled() {
            return Err(WritingError::Cancelled);
        }
        if raw::seq_num() != before {
            break;
        }
        if Instant::now() >= deadline {
            return Err(WritingError::NoSelection);
        }
        std::thread::sleep(COPY_POLL);
    }
    let text = read_text()?.unwrap_or_default();
    drop(guard);
    if text.trim().is_empty() {
        return Err(WritingError::NoSelection);
    }
    Ok(text)
}

/// Puts `text` on the clipboard, pastes it into the focused application with
/// `Ctrl+V`, then puts the user's clipboard back.
pub(super) fn replace(text: &str, cancel: &CancellationToken) -> Result<(), WritingError> {
    if cancel.is_cancelled() {
        return Err(WritingError::Cancelled);
    }
    let guard = ClipboardGuard::save()?;
    write_text(text)?;
    send_ctrl(co::VK::CHAR_V, cancel)?;
    // The application reads the clipboard after `SendInput` returns.
    std::thread::sleep(PASTE_WAIT);
    drop(guard);
    Ok(())
}

/// The most bytes of the user's clipboard that are copied, in all formats. A
/// format that does not fit is left out and noted. No number in the spec
/// covers it.
const MAX_SAVED: usize = 64 * 1024 * 1024;

/// One format of the user's clipboard, copied.
struct Saved {
    format: u32,
    bytes: Vec<u8>,
}

/// The user's clipboard, copied before it is used and put back when this
/// drops, errors and panics included.
struct ClipboardGuard {
    saved: Vec<Saved>,
}

impl ClipboardGuard {
    fn save() -> Result<Self, WritingError> {
        // Closed when `_open` drops, whatever the copy does.
        let _open = Clipboard::new().map_err(clipboard)?;
        Ok(Self { saved: save_open() })
    }
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        if let Err(error) = put_back(&self.saved) {
            note(&format!("the clipboard could not be put back: {error}"));
        }
    }
}

/// Whether a format is a block of memory this plugin can copy. The handles of
/// a bitmap, a palette or a metafile are not, and a private format may not be
/// one: the system builds the first ones back from the `DIB` formats.
const fn is_copyable(format: u32) -> bool {
    !matches!(
        format,
        2 | 3 | 9 | 14 | 0x80 | 0x82 | 0x83 | 0x8E | 0x200..=0x3FF
    )
}

/// Why a format of the user's clipboard was not copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Skip {
    Unreadable,
    TooLarge(usize),
}

/// Copies every format of the open clipboard within [`MAX_SAVED`]; a format
/// that cannot be read or does not fit is left out and noted.
fn save_open() -> Vec<Saved> {
    keep_formats(
        EnumFormats::new().filter(|format| is_copyable(*format)),
        |format| raw::size(format).map(NonZeroUsize::get),
        |format, size| {
            let mut bytes = Vec::with_capacity(size);
            raw::get_vec(format, &mut bytes).ok().map(|_read| bytes)
        },
        note_skipped,
    )
}

/// Keeps the formats that can be read while their total stays within
/// [`MAX_SAVED`], reporting each one left out.
fn keep_formats(
    formats: impl IntoIterator<Item = u32>,
    mut size_of: impl FnMut(u32) -> Option<usize>,
    mut read: impl FnMut(u32, usize) -> Option<Vec<u8>>,
    mut skipped: impl FnMut(u32, Skip),
) -> Vec<Saved> {
    let mut saved = Vec::new();
    let mut total = 0_usize;
    for format in formats {
        let Some(size) = size_of(format) else {
            skipped(format, Skip::Unreadable);
            continue;
        };
        if total.saturating_add(size) > MAX_SAVED {
            skipped(format, Skip::TooLarge(size));
            continue;
        }
        let Some(bytes) = read(format, size) else {
            skipped(format, Skip::Unreadable);
            continue;
        };
        total += size;
        saved.push(Saved { format, bytes });
    }
    saved
}

/// Says on stderr why a format of the user's clipboard was left out.
fn note_skipped(format: u32, skipped: Skip) {
    match skipped {
        Skip::Unreadable => note(&format!("clipboard format {format} could not be read")),
        Skip::TooLarge(size) => note(&format!(
            "clipboard format {format} was not saved: {size} bytes would take the copy past the {MAX_SAVED} byte limit"
        )),
    }
}

/// Replaces the clipboard with the copy: empty when the user's was empty.
fn put_back(saved: &[Saved]) -> Result<(), WritingError> {
    let _open = Clipboard::new().map_err(clipboard)?;
    raw::empty().map_err(clipboard)?;
    for one in saved {
        raw::set_without_clear(one.format, &one.bytes).map_err(clipboard)?;
    }
    Ok(())
}

/// Copies the clipboard's text, `None` when it holds no text.
fn read_text() -> Result<Option<String>, WritingError> {
    let _open = Clipboard::new().map_err(clipboard)?;
    if !raw::is_format_avail(UNICODE_TEXT) {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    raw::get_vec(UNICODE_TEXT, &mut bytes).map_err(clipboard)?;
    // The block may run past the text's terminator: read up to it.
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16(&units).map(Some).map_err(|error| {
        WritingError::Clipboard(format!("the clipboard text is not UTF-16: {error}"))
    })
}

/// Replaces the clipboard with `text`.
fn write_text(text: &str) -> Result<(), WritingError> {
    let bytes: Vec<u8> = text
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    let _open = Clipboard::new().map_err(clipboard)?;
    // `set` empties the clipboard first.
    raw::set(UNICODE_TEXT, &bytes).map_err(clipboard)
}

/// Sends `Ctrl` and one key to the application that has the focus.
fn send_ctrl(key: co::VK, cancel: &CancellationToken) -> Result<(), WritingError> {
    if cancel.is_cancelled() {
        return Err(WritingError::Cancelled);
    }
    let inputs = [
        key_event(co::VK::CONTROL, false),
        key_event(key, false),
        key_event(key, true),
        key_event(co::VK::CONTROL, true),
    ];
    let sent = SendInput(&inputs)
        .map_err(|error| WritingError::Clipboard(format!("the keys were refused: {error}")))?;
    let expected = u32::try_from(inputs.len()).unwrap_or(u32::MAX);
    if sent != expected {
        return Err(WritingError::Clipboard(format!(
            "the system took {sent} of {expected} key events"
        )));
    }
    Ok(())
}

/// One keyboard event, pressed or released.
fn key_event(key: co::VK, released: bool) -> HwKbMouse {
    HwKbMouse::Kb(KEYBDINPUT {
        wVk: key,
        dwFlags: if released {
            co::KEYEVENTF::KEYUP
        } else {
            co::KEYEVENTF::default()
        },
        ..Default::default()
    })
}

/// A Windows refusal, as text.
fn clipboard(error: ErrorCode) -> WritingError {
    WritingError::Clipboard(error.to_string())
}

/// Says on stderr why a format was left out or the clipboard could not be put
/// back, without any text.
#[expect(
    clippy::print_stderr,
    reason = "a server on stdio has only its error output to say why a format was left out or the clipboard could not be put back"
)]
fn note(message: &str) {
    eprintln!("jarvis-writing: {message}");
}

#[cfg(test)]
mod tests {
    use super::{MAX_SAVED, Skip, is_copyable, keep_formats};

    #[test]
    fn a_format_in_memory_is_copied_and_a_gdi_handle_is_not() {
        // CF_TEXT, CF_DIB, CF_UNICODETEXT, CF_HDROP, and a registered format.
        for format in [1, 8, 13, 15, 0xC0A0] {
            assert!(is_copyable(format), "{format}");
        }
        // CF_BITMAP, CF_METAFILEPICT, CF_PALETTE, CF_ENHMETAFILE, the display
        // formats, and the private and GDI ranges.
        for format in [
            2, 3, 9, 14, 0x80, 0x82, 0x83, 0x8E, 0x200, 0x2FF, 0x300, 0x3FF,
        ] {
            assert!(!is_copyable(format), "{format}");
        }
    }

    #[test]
    fn a_format_too_large_leaves_room_for_the_next_one() {
        let sizes = [(1, Some(8)), (2, Some(MAX_SAVED + 1)), (3, Some(4))];
        let mut skipped = Vec::new();
        let saved = keep_formats(
            [1, 2, 3],
            |format| sizes[format as usize - 1].1,
            |_format, size| Some(vec![7; size]),
            |format, skipped_reason| skipped.push((format, skipped_reason)),
        );
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[0].format, 1);
        assert_eq!(saved[1].format, 3);
        assert_eq!(saved[1].bytes, vec![7; 4]);
        assert_eq!(skipped, vec![(2, Skip::TooLarge(MAX_SAVED + 1))]);
    }

    #[test]
    fn an_unreadable_format_is_reported_without_using_the_budget() {
        let sizes = [Some(MAX_SAVED), Some(MAX_SAVED), None];
        let mut skipped = Vec::new();
        let saved = keep_formats(
            [1, 2, 3],
            |format| sizes[format as usize - 1],
            |format, _size| (format == 2).then_some(vec![2_u8]),
            |format, skipped_reason| skipped.push((format, skipped_reason)),
        );
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].format, 2);
        assert_eq!(skipped, vec![(1, Skip::Unreadable), (3, Skip::Unreadable)]);
    }
}
