//! The clipboard: the user's content copied before it is used, and put back
//! when the call ends, errors and panics included.
//!
//! The copy is made of bytes this plugin owns, one block per format. It is not
//! `OleGetClipboard`'s data object: that is a live view of the clipboard, so
//! once the clipboard holds another text it serves that text, and putting it
//! back would restore nothing of the user's.

#![expect(
    unsafe_code,
    reason = "`SendInput`, the keys that make the application copy or paste, is an unsafe system call; the clipboard itself goes through `clipboard-win`"
)]

use std::time::{Duration, Instant};

use clipboard_win::{Clipboard, EnumFormats, ErrorCode, raw};
use tokio_util::sync::CancellationToken;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_C, VK_CONTROL, VK_V,
};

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
    send_ctrl(VK_C, cancel)?;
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
    send_ctrl(VK_V, cancel)?;
    // The application reads the clipboard after `SendInput` returns.
    std::thread::sleep(PASTE_WAIT);
    drop(guard);
    Ok(())
}

/// The most bytes of the user's clipboard that are copied, in all formats. A
/// larger content is put back without its last formats. No number in the
/// spec covers it.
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

/// Copies every format of the open clipboard, up to [`MAX_SAVED`]; a format
/// that cannot be read is left out.
fn save_open() -> Vec<Saved> {
    let mut saved = Vec::new();
    let mut total = 0_usize;
    for format in EnumFormats::new().filter(|format| is_copyable(*format)) {
        let Some(size) = raw::size(format) else {
            continue;
        };
        total = total.saturating_add(size.get());
        if total > MAX_SAVED {
            continue;
        }
        let mut bytes = Vec::with_capacity(size.get());
        if raw::get_vec(format, &mut bytes).is_ok() {
            saved.push(Saved { format, bytes });
        }
    }
    saved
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
fn send_ctrl(key: VIRTUAL_KEY, cancel: &CancellationToken) -> Result<(), WritingError> {
    if cancel.is_cancelled() {
        return Err(WritingError::Cancelled);
    }
    let inputs = [
        key_event(VK_CONTROL, false),
        key_event(key, false),
        key_event(key, true),
        key_event(VK_CONTROL, true),
    ];
    let size = i32::try_from(std::mem::size_of::<INPUT>()).map_err(|error| {
        WritingError::Clipboard(format!("the key event size is not usable: {error}"))
    })?;
    // SAFETY: `inputs` is a whole array of keyboard events.
    let sent = unsafe { SendInput(&inputs, size) };
    let expected = u32::try_from(inputs.len()).unwrap_or(u32::MAX);
    if sent != expected {
        return Err(WritingError::Clipboard(format!(
            "the system took {sent} of {expected} key events"
        )));
    }
    Ok(())
}

/// One keyboard event, pressed or released.
fn key_event(key: VIRTUAL_KEY, released: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: 0,
                dwFlags: if released {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS::default()
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// A Windows refusal, as text.
fn clipboard(error: ErrorCode) -> WritingError {
    WritingError::Clipboard(error.to_string())
}

/// Says on stderr why the clipboard could not be put back, without any text.
#[expect(
    clippy::print_stderr,
    reason = "a server on stdio has only its error output to say why it could not put the clipboard back"
)]
fn note(message: &str) {
    eprintln!("jarvis-writing: {message}");
}

#[cfg(test)]
mod tests {
    use super::is_copyable;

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
}
