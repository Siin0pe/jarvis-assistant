//! Windows: `COM` started on this thread for as long as a call needs it.

#![expect(
    unsafe_code,
    reason = "COM is started and stopped by two unsafe functions; this guard pairs them"
)]

use windows::Win32::System::Com::{COINIT, CoInitializeEx, CoUninitialize};

use crate::error::DesktopError;

/// A `COM` apartment, released when the call ends, errors and panics included.
pub(super) struct Apartment;

impl Apartment {
    /// Starts `COM` on this thread, with the threads `model` its interfaces
    /// ask for.
    pub(super) fn init(model: COINIT) -> Result<Self, DesktopError> {
        // SAFETY: no reserved value, and the apartment is released by `Drop`.
        let initialized = unsafe { CoInitializeEx(None, model) };
        initialized
            .ok()
            .map_err(DesktopError::system("COM could not start"))?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: this thread initialized COM once, and this balances it.
        unsafe { CoUninitialize() };
    }
}
