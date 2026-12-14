//! The window that has the focus, and the focus given back to it: Jarvis's
//! card takes it between the read of a selection and its replacement, and
//! `Ctrl+V` goes to the window that has it.
//!
//! Windows lets a process set the foreground window only when it shares the
//! input of the thread that has it ([`SetForegroundWindow`]'s conditions).
//! The plugin, a background process, attaches its thread's input to that
//! thread for the call, then detaches it.
//!
//! [`SetForegroundWindow`]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow

#![expect(
    unsafe_code,
    reason = "the foreground window is an unsafe system API, wrapped in the smallest safe seam"
)]

use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow,
    SW_RESTORE, SetForegroundWindow, ShowWindow,
};

use super::super::ports::Window;
use crate::error::WritingError;

/// How long the window may take to come to the front, as long as the
/// clipboard's copy is given (`clipboard::COPY_WAIT`). No number in the spec
/// covers it.
const FOCUS_WAIT: Duration = Duration::from_millis(500);

/// How often the foreground window is looked at while it is waited for. A
/// tenth of [`FOCUS_WAIT`].
const FOCUS_POLL: Duration = Duration::from_millis(10);

/// The window that has the focus; `None` when none has it.
pub(super) fn focused() -> Option<Window> {
    // SAFETY: no argument; the call returns a handle, null when no window
    // has the focus.
    let window = unsafe { GetForegroundWindow() };
    (!window.is_invalid()).then(|| Window::new(window.0.addr()))
}

/// Gives the focus back to `window`, and waits until the system reports it
/// in front.
pub(super) fn focus(window: Window, cancel: &CancellationToken) -> Result<(), WritingError> {
    if focused() == Some(window) {
        return Ok(());
    }
    let handle = HWND(std::ptr::without_provenance_mut(window.raw()));
    // SAFETY: `IsWindow` takes any value and says whether it names a window.
    if !unsafe { IsWindow(Some(handle)) }.as_bool() {
        return Err(WritingError::FocusLost);
    }
    {
        let _attached = Attached::to_foreground();
        // SAFETY: `handle` names a window (checked above); each call only
        // asks the system to show or raise it, and a refusal is read below.
        unsafe {
            if IsIconic(handle).as_bool() {
                // The previous state is returned, not an error.
                let _was_visible: bool = ShowWindow(handle, SW_RESTORE).as_bool();
            }
            if let Err(error) = BringWindowToTop(handle) {
                note(&format!("the window could not be raised: {error}"));
            }
            let _foreground: bool = SetForegroundWindow(handle).as_bool();
        }
    }
    let deadline = Instant::now() + FOCUS_WAIT;
    loop {
        if cancel.is_cancelled() {
            return Err(WritingError::Cancelled);
        }
        if focused() == Some(window) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(WritingError::FocusLost);
        }
        std::thread::sleep(FOCUS_POLL);
    }
}

/// This thread's input attached to the foreground window's thread, detached
/// when this drops.
struct Attached {
    /// This thread and the foreground one, when they were attached.
    threads: Option<(u32, u32)>,
}

impl Attached {
    fn to_foreground() -> Self {
        // SAFETY: the calls take no pointer but the optional process id,
        // left out; a null window gives thread 0, which is not attached.
        let threads = unsafe {
            let ours = GetCurrentThreadId();
            let theirs = GetWindowThreadProcessId(GetForegroundWindow(), None);
            (theirs != 0 && theirs != ours && AttachThreadInput(ours, theirs, true).as_bool())
                .then_some((ours, theirs))
        };
        Self { threads }
    }
}

impl Drop for Attached {
    fn drop(&mut self) {
        if let Some((ours, theirs)) = self.threads {
            // SAFETY: the two threads were attached by `to_foreground`.
            if !unsafe { AttachThreadInput(ours, theirs, false) }.as_bool() {
                note("the input of the foreground thread could not be detached");
            }
        }
    }
}

/// Says on stderr what the system refused, without any text of the user.
#[expect(
    clippy::print_stderr,
    reason = "a server on stdio has only its error output to say what the system refused"
)]
fn note(message: &str) {
    eprintln!("jarvis-writing: {message}");
}
