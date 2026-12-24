//! The battery's charge and whether the computer is plugged in, read from
//! the system; `None` on a computer with no battery.

use crate::power::Battery;

mod contract;
use contract::BatteryReader;

// One module per system (ADR-0014).
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use self::windows::SystemBattery;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use self::linux::SystemBattery;

#[cfg(not(any(windows, target_os = "linux")))]
mod other;
#[cfg(not(any(windows, target_os = "linux")))]
use self::other::SystemBattery;

/// The battery of this computer, if it has one.
pub(crate) fn read() -> Option<Battery> {
    SystemBattery.read()
}
