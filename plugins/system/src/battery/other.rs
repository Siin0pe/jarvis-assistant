//! The other systems: the battery is not read yet.

use super::contract::BatteryReader;
use crate::power::Battery;

/// The system's battery.
pub(super) struct SystemBattery;

impl BatteryReader for SystemBattery {
    fn read(&self) -> Option<Battery> {
        None
    }
}
