//! The clipboard: the user's content saved before it is used, and put back
//! when the call ends, errors and panics included.

#![expect(
    unsafe_code,
    reason = "the Windows clipboard is an unsafe system API, wrapped in the smallest safe seam"
)]

use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{
    CF_UNICODETEXT, OleFlushClipboard, OleGetClipboard, OleSetClipboard,
};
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
    let before = unsafe { GetClipboardSequenceNumber() };
    send_ctrl(VK_C, cancel)?;
    let deadline = Instant::now() + COPY_WAIT;
    loop {
        if cancel.is_cancelled() {
            return Err(WritingError::Cancelled);
        }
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

/// The user's clipboard as OLE held it, put back when the call ends.
struct ClipboardGuard {
    previous: IDataObject,
}

impl ClipboardGuard {
    fn save() -> Result<Self, WritingError> {
        // SAFETY: the caller runs in an OLE apartment.
        let previous = unsafe { OleGetClipboard() }.map_err(|error| {
            WritingError::Clipboard(format!("the clipboard could not be saved: {error}"))
        })?;
        Ok(Self { previous })
    }
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        // SAFETY: the caller runs in an OLE apartment, and `previous` is a
        // data object this process owns.
        match unsafe { OleSetClipboard(&self.previous) } {
            Ok(()) => {
                // SAFETY: the object is now on the clipboard; rendering it
                // makes it survive this process.
                if let Err(error) = unsafe { OleFlushClipboard() } {
                    note(&format!("the clipboard could not be flushed: {error}"));
                }
            }
            Err(error) => note(&format!("the clipboard could not be put back: {error}")),
        }
    }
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
    unsafe {
        EmptyClipboard().map_err(clipboard)?;
        let mut units: Vec<u16> = text.encode_utf16().collect();
        units.push(0);
        let bytes = units.len() * std::mem::size_of::<u16>();
        let allocated = GlobalAlloc(GMEM_MOVEABLE, bytes).map_err(clipboard)?;
        // The block belongs to the clipboard once `SetClipboardData` succeeds;
        // until then, `Owned` frees it on every path out.
        let owned = Owned::new(allocated);
        let global = *owned;
        let pointer = GlobalLock(global).cast::<u16>();
        if pointer.is_null() {
            return Err(WritingError::Clipboard(
                "the clipboard text could not be locked".to_owned(),
            ));
        }
        std::ptr::copy_nonoverlapping(units.as_ptr(), pointer, units.len());
        unlock(global)?;
        match SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(global.0))) {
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
