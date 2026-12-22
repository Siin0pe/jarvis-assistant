//! Windows: `GetSystemPowerStatus`.

#![expect(
    unsafe_code,
    reason = "GetSystemPowerStatus is one unsafe call: winsafe 0.0.29 lacks it, and starship-battery 0.12 brings an unmaintained crate (JAR-313)"
)]

use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

use crate::power::Battery;

/// `BatteryFlag`'s bit for « no system battery ».
const NO_BATTERY: u8 = 128;
/// The value Windows gives for a field it does not know.
const UNKNOWN: u8 = 255;

pub(super) fn read() -> Option<Battery> {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a valid, writable structure for the call.
    unsafe { GetSystemPowerStatus(&raw mut status) }.ok()?;
    if status.BatteryFlag == UNKNOWN || status.BatteryFlag & NO_BATTERY != 0 {
        return None;
    }
    let percent = (status.BatteryLifePercent <= 100).then_some(status.BatteryLifePercent);
    let plugged = match status.ACLineStatus {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    Some(Battery { percent, plugged })
}
