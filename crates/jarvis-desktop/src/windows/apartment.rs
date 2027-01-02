//! Windows: `COM` started on this thread for as long as a call needs it.

#![expect(
    unsafe_code,
    reason = "COM is started, stopped and kept running by unsafe functions; this guard pairs them"
)]

use std::sync::OnceLock;

use windows::Win32::System::Com::{COINIT, CoIncrementMTAUsage, CoInitializeEx, CoUninitialize};
use windows::core::Result as SysResult;

use crate::error::DesktopError;

/// Keeps `COM` running until the process ends, whatever apartments come and
/// go. When the last one goes, `COM` stops for the whole process, and a
/// second screen capture in it ends in an access violation.
fn keep_running() -> SysResult<()> {
    static KEPT: OnceLock<SysResult<()>> = OnceLock::new();
    // SAFETY: no argument; the count is never given back, on purpose.
    KEPT.get_or_init(|| unsafe { CoIncrementMTAUsage() }.map(drop))
        .clone()
}

/// A `COM` apartment, released when the call ends, errors and panics included.
pub(super) struct Apartment;

impl Apartment {
    /// Starts `COM` on this thread, with the threads `model` its interfaces
    /// ask for.
    pub(super) fn init(model: COINIT) -> Result<Self, DesktopError> {
        keep_running().map_err(DesktopError::system("COM could not be kept running"))?;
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
        // SAFETY: this thread initialised COM once, and this balances it.
        unsafe { CoUninitialize() };
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use windows::Win32::System::Com::{
        APTTYPE, APTTYPEQUALIFIER, COINIT_APARTMENTTHREADED, CoGetApartmentType,
    };

    use super::Apartment;

    /// Without it, the second capture of the screen plugin ends the process.
    #[test]
    fn com_still_runs_once_the_last_apartment_is_released() {
        drop(Apartment::init(COINIT_APARTMENTTHREADED).expect("COM started"));

        let told = thread::spawn(|| {
            let (mut kind, mut qualifier) = (APTTYPE::default(), APTTYPEQUALIFIER::default());
            // SAFETY: both pointers are to locals that outlive the call.
            unsafe { CoGetApartmentType(&raw mut kind, &raw mut qualifier) }
        })
        .join()
        .expect("the thread ends");

        assert!(told.is_ok(), "COM stopped with the apartment: {told:?}");
    }
}
