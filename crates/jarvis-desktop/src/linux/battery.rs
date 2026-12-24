//! Linux: the first battery of `/sys/class/power_supply`.

use std::fs;
use std::path::Path;

use crate::battery::Battery;
use crate::contract::BatteryReader;

const SUPPLIES: &str = "/sys/class/power_supply";

/// The system's battery.
pub(crate) struct SystemBattery;

impl BatteryReader for SystemBattery {
    fn read(&self) -> Option<Battery> {
        let supplies = fs::read_dir(SUPPLIES).ok()?;
        let mut batteries: Vec<_> = supplies
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|supply| field(supply, "type").as_deref() == Some("Battery"))
            .collect();
        batteries.sort();
        let battery = batteries.first()?;
        let percent = field(battery, "capacity")
            .and_then(|capacity| capacity.parse::<u8>().ok())
            .filter(|percent| *percent <= 100);
        let plugged = match field(battery, "status").as_deref() {
            Some("Charging" | "Full" | "Not charging") => Some(true),
            Some("Discharging") => Some(false),
            _ => None,
        };
        Some(Battery { percent, plugged })
    }
}

/// One of the supply's files, trimmed.
fn field(supply: &Path, name: &str) -> Option<String> {
    fs::read_to_string(supply.join(name))
        .ok()
        .map(|text| text.trim().to_owned())
}
