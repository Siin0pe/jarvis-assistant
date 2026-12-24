//! What the battery reading needs from a system (ADR-0014): each system's
//! `SystemBattery` implements it.

use crate::power::Battery;

/// Reads the computer's battery.
pub(super) trait BatteryReader {
    /// The battery, `None` without one or where it is not read.
    fn read(&self) -> Option<Battery>;
}
