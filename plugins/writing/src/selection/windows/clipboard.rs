//! The clipboard: the user's content copied before it is used, and put back
//! when the call ends, errors and panics included.
//!
//! The copy is made of bytes this plugin owns, one block per format. It is not
//! `OleGetClipboard`'s data object: that is a live view of the clipboard, so
//! once the clipboard holds another text it serves that text, and putting it
//! back would restore nothing of the user's.

#![expect(
    unsafe_code,
    reason = "the Windows clipboard is an unsafe system API, wrapped in the smallest safe seam"
)]

use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_C, VK_CONTROL, VK_V,
};
use windows::core::Owned;

use crate::error::WritingError;

/// How long the application may take to put its selection on the clipboard.
/// **Proposed**, to be confirmed by the human: no number in the spec.
const COPY_WAIT: Duration = Duration::from_millis(500);

/// How often the clipboard is looked at while the copy is waited for.
/// **Proposed**: a tenth of [`COPY_WAIT`].
const COPY_POLL: Duration = Duration::from_millis(10);

/// How long the application is given to read the clipboard before the previous
/// content is put back. **Proposed**, to be confirmed by the human: a synthetic
/// paste is asynchronous, and no number in the spec covers it.
const PASTE_WAIT: Duration = Duration::from_millis(500);

/// Reads the selection through the clipboard: `Ctrl+C` on the focused
/// application, with the user's clipboard saved and put back afterwards.
pub(super) fn copy_selection(cancel: &CancellationToken) -> Result<String, WritingError> {
    let guard = ClipboardGuard::save()?;
    // SAFETY: `GetClipboardSequenceNumber` takes no argument and reads a
    // counter (0 without access to the window station); it needs no open
    // clipboard.
    let before = unsafe { GetClipboardSequenceNumber() };
    send_ctrl(VK_C, cancel)?;
    let deadline = Instant::now() + COPY_WAIT;
    loop {
        if cancel.is_cancelled() {
            return Err(WritingError::Cancelled);
        }
        // SAFETY: as above, a call with no argument that only reads a counter.
        if unsafe { GetClipboardSequenceNumber() } != before {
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
/// larger content is put back without its last formats. **Proposed**, to be
/// confirmed by the human: no number in the spec.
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
        // SAFETY: the clipboard is closed whatever the copy does.
        unsafe {
            OpenClipboard(None).map_err(clipboard)?;
            let saved = save_open();
            let closed = CloseClipboard();
            match (saved, closed) {
                (Err(error), _) => Err(error),
                (Ok(_), Err(error)) => Err(clipboard(error)),
                (Ok(saved), Ok(())) => Ok(Self { saved }),
            }
        }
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

/// Copies every format of the open clipboard, up to [`MAX_SAVED`].
fn save_open() -> Result<Vec<Saved>, WritingError> {
    let mut saved = Vec::new();
    let mut total = 0_usize;
    // SAFETY: the clipboard is open on this thread, and each block is locked
    // only while its bytes are copied.
    unsafe {
        let mut format = EnumClipboardFormats(0);
        while format != 0 {
            if is_copyable(format)
                && let Ok(handle) = GetClipboardData(format)
            {
                let global = HGLOBAL(handle.0);
                let size = GlobalSize(global);
                total = total.saturating_add(size);
                if size > 0 && total <= MAX_SAVED {
                    let pointer = GlobalLock(global).cast::<u8>();
                    if !pointer.is_null() {
                        let bytes = std::slice::from_raw_parts(pointer, size).to_vec();
                        unlock(global)?;
                        saved.push(Saved { format, bytes });
                    }
                }
            }
            format = EnumClipboardFormats(format);
        }
    }
    Ok(saved)
}

/// Replaces the clipboard with the copy: empty when the user's was empty.
fn put_back(saved: &[Saved]) -> Result<(), WritingError> {
    // SAFETY: the clipboard is closed whatever the write does.
    unsafe {
        OpenClipboard(None).map_err(clipboard)?;
        let written = put_back_open(saved);
        let closed = CloseClipboard();
        match (written, closed) {
            (Err(error), _) => Err(error),
            (Ok(()), Err(error)) => Err(clipboard(error)),
            (Ok(()), Ok(())) => Ok(()),
        }
    }
}

/// Writes the copy while the clipboard is open.
fn put_back_open(saved: &[Saved]) -> Result<(), WritingError> {
    // SAFETY: the clipboard is open on this thread.
    unsafe { EmptyClipboard().map_err(clipboard)? };
    for one in saved {
        put(one.format, &one.bytes)?;
    }
    Ok(())
}

/// Copies the clipboard's text, `None` when it holds no text.
fn read_text() -> Result<Option<String>, WritingError> {
    // SAFETY: the caller runs in an OLE apartment, and the clipboard is
    // closed whatever the read does.
    unsafe {
        OpenClipboard(None).map_err(clipboard)?;
        let read = read_open();
        let closed = CloseClipboard();
        match (read, closed) {
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(clipboard(error)),
            (Ok(text), Ok(())) => Ok(text),
        }
    }
}

/// Reads the clipboard while it is open.
fn read_open() -> Result<Option<String>, WritingError> {
    // SAFETY: the clipboard is open on this thread.
    unsafe {
        let format = u32::from(CF_UNICODETEXT.0);
        if IsClipboardFormatAvailable(format).is_err() {
            return Ok(None);
        }
        let handle = GetClipboardData(format).map_err(clipboard)?;
        let global = HGLOBAL(handle.0);
        let pointer = GlobalLock(global).cast::<u16>();
        if pointer.is_null() {
            return Ok(None);
        }
        // The block is bounded, so a missing terminator cannot read past it.
        let capacity = GlobalSize(global) / std::mem::size_of::<u16>();
        let mut length = 0usize;
        while length < capacity && *pointer.add(length) != 0 {
            length += 1;
        }
        let units = std::slice::from_raw_parts(pointer, length);
        let text = String::from_utf16(units);
        unlock(global)?;
        match text {
            Ok(text) => Ok(Some(text)),
            Err(error) => Err(WritingError::Clipboard(format!(
                "the clipboard text is not UTF-16: {error}"
            ))),
        }
    }
}

/// Replaces the clipboard with `text`.
fn write_text(text: &str) -> Result<(), WritingError> {
    // SAFETY: the caller runs in an OLE apartment, and the clipboard is
    // closed whatever the write does.
    unsafe {
        OpenClipboard(None).map_err(clipboard)?;
        let written = write_open(text);
        let closed = CloseClipboard();
        match (written, closed) {
            (Err(error), _) => Err(error),
            (Ok(()), Err(error)) => Err(clipboard(error)),
            (Ok(()), Ok(())) => Ok(()),
        }
    }
}

/// Writes the clipboard while it is open.
fn write_open(text: &str) -> Result<(), WritingError> {
    // SAFETY: the clipboard is open on this thread.
    unsafe { EmptyClipboard().map_err(clipboard)? };
    let bytes: Vec<u8> = text
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    put(u32::from(CF_UNICODETEXT.0), &bytes)
}

/// Puts one format on the open clipboard, in a block of its own.
fn put(format: u32, bytes: &[u8]) -> Result<(), WritingError> {
    // SAFETY: the clipboard is open on this thread.
    unsafe {
        let allocated = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(clipboard)?;
        // The block belongs to the clipboard once `SetClipboardData` succeeds;
        // until then, `Owned` frees it on every path out.
        let owned = Owned::new(allocated);
        let global = *owned;
        let pointer = GlobalLock(global).cast::<u8>();
        if pointer.is_null() {
            return Err(WritingError::Clipboard(
                "the clipboard text could not be locked".to_owned(),
            ));
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), pointer, bytes.len());
        unlock(global)?;
        match SetClipboardData(format, Some(HANDLE(global.0))) {
            Ok(_) => {
                std::mem::forget(owned);
                Ok(())
            }
            Err(error) => Err(clipboard(error)),
        }
    }
}

/// Releases a clipboard block, whose unlock reports `0` as success too.
fn unlock(global: HGLOBAL) -> Result<(), WritingError> {
    // SAFETY: `global` is a block this call owns.
    if let Err(error) = unsafe { GlobalUnlock(global) }
        && !error.code().is_ok()
    {
        return Err(WritingError::Clipboard(format!(
            "the clipboard text could not be unlocked: {error}"
        )));
    }
    Ok(())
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
#[expect(
    clippy::needless_pass_by_value,
    reason = "the function is passed to `map_err`, which hands the error over by value"
)]
fn clipboard(error: windows::core::Error) -> WritingError {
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
