//! Windows: the selection through UI Automation, with the clipboard as a
//! fallback, and the focus given back to the window it is read in. The
//! clipboard is saved before it is used and put back afterwards, errors and
//! panics included.

#![expect(
    unsafe_code,
    reason = "OLE is an unsafe system API, wrapped in the smallest safe seam"
)]

use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};

use super::ports::{Selection, Window};
use super::text::normalize;
use crate::error::WritingError;

mod clipboard;
mod focus;
mod uia;

/// The implementation of [`Selection`] over UI Automation and the clipboard.
#[derive(Debug, Default)]
pub struct SystemSelection {
    /// One clipboard and one focused application: two calls do not overlap.
    lock: Mutex<()>,
}

impl SystemSelection {
    /// The backend of this system.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl Selection for SystemSelection {
    fn read(&self, cancel: &CancellationToken) -> Result<String, WritingError> {
        let _locked = self.lock.lock();
        with_ole(|| read_locked(cancel))
    }

    fn replace(
        &self,
        expected: &str,
        text: &str,
        cancel: &CancellationToken,
    ) -> Result<(), WritingError> {
        let _locked = self.lock.lock();
        with_ole(|| {
            let current = read_locked(cancel)?;
            if current.trim().is_empty() {
                return Err(WritingError::NoSelection);
            }
            checked(&current, expected)?;
            clipboard::replace(text, cancel)
        })
    }

    fn focused(&self) -> Option<Window> {
        focus::focused()
    }

    fn focus(&self, window: Window, cancel: &CancellationToken) -> Result<(), WritingError> {
        let _locked = self.lock.lock();
        focus::focus(window, cancel)
    }
}

/// The selection, without taking the lock its caller already holds.
fn read_locked(cancel: &CancellationToken) -> Result<String, WritingError> {
    if cancel.is_cancelled() {
        return Err(WritingError::Cancelled);
    }
    if let Some(text) = uia::selection() {
        let text = normalize(&text);
        if !text.trim().is_empty() {
            return Ok(text);
        }
    }
    let text = clipboard::copy_selection(cancel)?;
    Ok(normalize(&text))
}

/// Refuses a replacement when the selection is no longer `expected`.
fn checked(current: &str, expected: &str) -> Result<(), WritingError> {
    if normalize(current) == normalize(expected) {
        Ok(())
    } else {
        Err(WritingError::SelectionChanged)
    }
}

/// Runs `work` in an OLE apartment of its own, released when it ends.
fn with_ole<T>(work: impl FnOnce() -> Result<T, WritingError>) -> Result<T, WritingError> {
    let _apartment = Apartment::init()?;
    work()
}

/// The OLE apartment of the blocking thread that runs one call.
struct Apartment {
    /// False when the thread already had COM in another mode: nothing to
    /// release then.
    initialized: bool,
}

impl Apartment {
    fn init() -> Result<Self, WritingError> {
        // SAFETY: no reserved value; the apartment is released by `Drop`.
        match unsafe { OleInitialize(None) } {
            Ok(()) => Ok(Self { initialized: true }),
            Err(error) if error.code() == RPC_E_CHANGED_MODE => Ok(Self { initialized: false }),
            Err(error) => Err(WritingError::Clipboard(format!(
                "OLE could not start: {error}"
            ))),
        }
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: this thread initialized OLE once, and this balances it.
            unsafe { OleUninitialize() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::checked;
    use crate::error::WritingError;

    #[test]
    fn a_replacement_refuses_a_changed_selection_and_reads_line_endings() {
        assert!(checked("un\r\ndeux", "un\ndeux").is_ok());
        assert!(matches!(
            checked("Autre", "Bonjour"),
            Err(WritingError::SelectionChanged)
        ));
    }
}
