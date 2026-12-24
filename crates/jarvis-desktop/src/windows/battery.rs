//! Windows: the power manager of the Windows Runtime, whose calls are safe.

use windows::System::Power::{BatteryStatus, PowerManager, PowerSupplyStatus};

use crate::battery::Battery;
use crate::contract::BatteryReader;

/// The system's battery.
pub(crate) struct SystemBattery;

impl BatteryReader for SystemBattery {
    fn read(&self) -> Option<Battery> {
        battery(
            PowerManager::BatteryStatus().ok()?,
            PowerManager::RemainingChargePercent().ok(),
            PowerManager::PowerSupplyStatus().ok(),
        )
    }
}

/// The battery as Windows tells it, `None` without one: Windows then says
/// 100 %, which is no battery's charge.
fn battery(
    status: BatteryStatus,
    percent: Option<i32>,
    supply: Option<PowerSupplyStatus>,
) -> Option<Battery> {
    if status == BatteryStatus::NotPresent {
        return None;
    }
    Some(Battery {
        percent: percent
            .and_then(|percent| u8::try_from(percent).ok())
            .filter(|percent| *percent <= 100),
        plugged: match supply {
            Some(PowerSupplyStatus::NotPresent) => Some(false),
            // A charger too weak to charge is plugged in all the same.
            Some(PowerSupplyStatus::Inadequate | PowerSupplyStatus::Adequate) => Some(true),
            _ => None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::{Battery, BatteryStatus, PowerSupplyStatus, battery};

    #[test]
    fn a_battery_says_its_charge_and_whether_it_is_plugged_in() {
        let read = |percent, supply| battery(BatteryStatus::Discharging, percent, supply);
        let told = |percent, plugged| Some(Battery { percent, plugged });
        assert_eq!(
            read(Some(42), Some(PowerSupplyStatus::NotPresent)),
            told(Some(42), Some(false))
        );
        for charger in [PowerSupplyStatus::Adequate, PowerSupplyStatus::Inadequate] {
            assert_eq!(read(Some(0), Some(charger)), told(Some(0), Some(true)));
        }
        // What Windows does not know stays unknown, never a made-up value.
        assert_eq!(read(None, None), told(None, None));
        assert_eq!(read(Some(101), None), told(None, None));
        assert_eq!(read(Some(-1), None), told(None, None));
    }

    #[test]
    fn a_computer_without_a_battery_has_none() {
        let supply = Some(PowerSupplyStatus::Adequate);
        assert_eq!(battery(BatteryStatus::NotPresent, Some(100), supply), None);
    }
}
