//! A late-bound `IDispatch` and a `VARIANT` this code owns: the pieces of
//! `COM` that Word, `PowerPoint` and Excel are called through.

#![expect(
    unsafe_code,
    reason = "late-bound COM: `windows` reads and frees the values, but starting COM, finding the running application and calling it are unsafe; winsafe 0.0.29 panics on a value type it lacks (JAR-313)"
)]

mod call;

use windows::Win32::System::Com::{
    CLSIDFromProgID, COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, IDispatch,
};
use windows::Win32::System::Ole::GetActiveObject;
use windows::core::{HSTRING, IUnknown, Interface};

pub(crate) use call::{Dispatch, Value};

use crate::error::OfficeError;

/// `MK_E_UNAVAILABLE`: no running application in the Running Object Table.
const MK_E_UNAVAILABLE: i32 = i32::from_ne_bytes(0x8004_01E3_u32.to_ne_bytes());

/// Runs `work` in a `COM` apartment of its own, over the running `progid`.
///
/// `app` names the application in a refusal, for example `Word`. The
/// application's objects never leave the thread that reached them.
pub(crate) fn with_app<T>(
    progid: &str,
    app: &'static str,
    work: impl FnOnce(&Dispatch) -> Result<T, OfficeError>,
) -> Result<T, OfficeError> {
    let _apartment = Apartment::init(app)?;
    let application = active_object(progid, app)?;
    work(&application)
}

/// A `COM` apartment, released when the call ends, errors and panics included.
struct Apartment;

impl Apartment {
    fn init(app: &'static str) -> Result<Self, OfficeError> {
        // SAFETY: no reserved value, and the apartment is released by `Drop`.
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        initialized.ok().map_err(|error| OfficeError::App {
            app,
            message: format!("COM could not start: {error}"),
        })?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: this thread initialized COM once, and this balances it.
        unsafe { CoUninitialize() };
    }
}

/// The running application, through its automation interface.
fn active_object(name: &str, app: &'static str) -> Result<Dispatch, OfficeError> {
    let progid = HSTRING::from(name);
    // SAFETY: `progid` is a wide string that lives for the call.
    let clsid = unsafe { CLSIDFromProgID(&progid) }.map_err(|error| OfficeError::App {
        app,
        message: format!("{name} is not registered: {error}"),
    })?;
    let mut unknown: Option<IUnknown> = None;
    // SAFETY: `clsid` is valid and `unknown` is a valid out parameter.
    unsafe { GetActiveObject(&raw const clsid, None, &raw mut unknown) }.map_err(|error| {
        if error.code().0 == MK_E_UNAVAILABLE {
            OfficeError::NotRunning(app)
        } else {
            OfficeError::App {
                app,
                message: format!("cannot be reached: {error}"),
            }
        }
    })?;
    let unknown = unknown.ok_or(OfficeError::NotRunning(app))?;
    let dispatch: IDispatch = unknown.cast().map_err(|error| OfficeError::App {
        app,
        message: format!("its automation interface is missing: {error}"),
    })?;
    Ok(Dispatch::from_dispatch(app, dispatch))
}

#[cfg(test)]
mod tests;
