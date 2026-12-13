//! The battery's charge and whether the computer is plugged in, read from
//! the system; `None` on a computer with no battery.

use crate::power::Battery;

// One module per system (ADR-0014).
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use self::windows as system;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use self::linux as system;

#[cfg(not(any(windows, target_os = "linux")))]
mod other;
#[cfg(not(any(windows, target_os = "linux")))]
use self::other as system;

/// The battery of this computer, if it has one.
pub(crate) fn read() -> Option<Battery> {
    system::read()
}
