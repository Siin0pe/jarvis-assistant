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

use std::cell::Cell;
use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;
use winsafe::{AttachThreadInput, EnumWindows, GetCurrentThreadId, HWND, SysResult, co};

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
    HWND::GetForegroundWindow().map(|handle| name(&handle))
}

/// The window of the system's `handle`, as the plugin keeps it.
fn name(handle: &HWND) -> Window {
    Window::new(handle.ptr().addr())
}

/// The system's handle of `window`, found among the windows open now: a
/// window closed meanwhile has none, and no number is trusted as a handle.
fn open(window: Window) -> Option<HWND> {
    let found = Cell::new(None);
    // Stopping at the window found is reported as an error.
    let _stopped: SysResult<()> = EnumWindows(|handle: HWND| {
        let other = name(&handle) != window;
        if !other {
            found.set(Some(handle));
        }
        other
    });
    found.into_inner()
}

/// Gives the focus back to `window`, and waits until the system reports it
/// in front.
pub(super) fn focus(window: Window, cancel: &CancellationToken) -> Result<(), WritingError> {
    if focused() == Some(window) {
        return Ok(());
    }
    let handle = open(window).ok_or(WritingError::FocusLost)?;
    {
        let _attached = Attached::to_foreground();
        if handle.IsIconic() {
            // The previous state is returned, not an error.
            let _was_visible: bool = handle.ShowWindow(co::SW::RESTORE);
        }
        if let Err(error) = handle.BringWindowToTop() {
            note(&format!("the window could not be raised: {error}"));
        }
        // A refusal is read below: the window never comes to the front.
        let _foreground: bool = handle.SetForegroundWindow();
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
        let ours = GetCurrentThreadId();
        let threads = HWND::GetForegroundWindow()
            .map(|front| front.GetWindowThreadProcessId().0)
            .filter(|theirs| {
                *theirs != 0 && *theirs != ours && AttachThreadInput(ours, *theirs, true).is_ok()
            })
            .map(|theirs| (ours, theirs));
        Self { threads }
    }
}

impl Drop for Attached {
    fn drop(&mut self) {
        if let Some((ours, theirs)) = self.threads
            && let Err(error) = AttachThreadInput(ours, theirs, false)
        {
            note(&format!(
                "the input of the foreground thread could not be detached: {error}"
            ));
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

#[cfg(test)]
mod tests {
    use super::{EnumWindows, HWND, Window, name, open};

    #[test]
    fn a_window_is_found_by_its_name_and_a_closed_one_is_not() {
        let some = std::cell::Cell::new(None);
        let _stopped = EnumWindows(|handle: HWND| {
            some.set(Some(name(&handle)));
            false
        });
        // A session with no desktop, as a service has, opens no window.
        if let Some(window) = some.into_inner() {
            assert_eq!(open(window).as_ref().map(name), Some(window));
        }
        assert!(open(Window::new(0)).is_none());
        assert!(open(Window::new(usize::MAX)).is_none());
    }
}
