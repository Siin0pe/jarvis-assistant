//! Linux: the computer's batteries, from `/sys/class/power_supply`.

use std::fs;
use std::path::Path;

use crate::battery::Battery;
use crate::contract::BatteryReader;

const SUPPLIES: &str = "/sys/class/power_supply";

/// What a battery holds and what it can hold: in energy or in charge, as its
/// driver counts.
const CONTENTS: [(&str, &str); 2] = [("energy_now", "energy_full"), ("charge_now", "charge_full")];

/// The system's battery.
pub(crate) struct SystemBattery;

impl BatteryReader for SystemBattery {
    fn read(&self) -> Option<Battery> {
        read_from(Path::new(SUPPLIES))
    }
}

/// The batteries listed in `supplies` that power the computer, as one; `None`
/// without any.
fn read_from(supplies: &Path) -> Option<Battery> {
    let batteries: Vec<Supply> = fs::read_dir(supplies)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| Supply::read(&entry.path()))
        .filter(Supply::powers_the_computer)
        .collect();
    let percent = match batteries.as_slice() {
        [] => return None,
        [battery] => battery.percent,
        several => together(several),
    };
    let told = |plugged| batteries.iter().any(|battery| battery.plugged == plugged);
    // Of two batteries, one rests while the other is used: one that
    // discharges is enough to know the computer is on battery.
    let plugged = if told(Some(false)) {
        Some(false)
    } else {
        told(Some(true)).then_some(true)
    };
    Some(Battery { percent, plugged })
}

/// The charge of `batteries` as one, by what each can hold; `None` when they
/// do not all count it the same way.
fn together(batteries: &[Supply]) -> Option<u8> {
    (0..CONTENTS.len()).find_map(|unit| {
        let (mut now, mut full) = (0_u64, 0_u64);
        for battery in batteries {
            let (holds, can_hold) = battery.contents[unit]?;
            now = now.checked_add(holds)?;
            full = full.checked_add(can_hold)?;
        }
        percent(now.checked_mul(100)?.checked_div(full)?)
    })
}

fn percent(percent: u64) -> Option<u8> {
    u8::try_from(percent).ok().filter(|percent| *percent <= 100)
}

/// One entry of the folder, as its files describe it.
struct Supply {
    is_battery: bool,
    /// Whether it powers an accessory: a mouse, a keyboard, a headset.
    of_accessory: bool,
    percent: Option<u8>,
    plugged: Option<bool>,
    /// What it holds and can hold, for each of [`CONTENTS`].
    contents: [Option<(u64, u64)>; CONTENTS.len()],
}

impl Supply {
    fn read(folder: &Path) -> Self {
        let field = |name: &str| {
            fs::read_to_string(folder.join(name))
                .ok()
                .map(|text| text.trim().to_owned())
        };
        let number = |name: &str| field(name)?.parse::<u64>().ok();
        Self {
            is_battery: field("type").as_deref() == Some("Battery"),
            of_accessory: field("scope").as_deref() == Some("Device"),
            percent: number("capacity").and_then(percent),
            plugged: match field("status").as_deref() {
                Some("Charging" | "Full" | "Not charging") => Some(true),
                Some("Discharging") => Some(false),
                _ => None,
            },
            contents: CONTENTS.map(|(now, full)| number(now).zip(number(full))),
        }
    }

    fn powers_the_computer(&self) -> bool {
        self.is_battery && !self.of_accessory
    }
}

#[cfg(test)]
mod tests {
    use super::{Battery, fs, read_from};

    /// What is read of `supplies`, each a name and its files.
    fn read(supplies: &[(&str, &[(&str, &str)])]) -> Option<Battery> {
        let dir = tempfile::tempdir().expect("a folder");
        for (name, files) in supplies {
            let folder = dir.path().join(name);
            fs::create_dir(&folder).expect("created");
            for (file, text) in *files {
                fs::write(folder.join(file), format!("{text}\n")).expect("written");
            }
        }
        read_from(dir.path())
    }

    const MOUSE: (&str, &[(&str, &str)]) = (
        "hidpp_battery_0",
        &[
            ("type", "Battery"),
            ("scope", "Device"),
            ("capacity", "60"),
            ("status", "Discharging"),
        ],
    );

    #[test]
    fn an_accessory_s_battery_is_never_the_computer_s() {
        let mains: (&str, &[(&str, &str)]) = ("AC", &[("type", "Mains"), ("online", "1")]);
        assert_eq!(read(&[mains, MOUSE]), None);
        let own: (&str, &[(&str, &str)]) = (
            "macsmc-battery",
            &[("type", "Battery"), ("capacity", "80"), ("status", "Full")],
        );
        let told = Battery {
            percent: Some(80),
            plugged: Some(true),
        };
        assert_eq!(read(&[MOUSE, own]), Some(told));
    }

    #[test]
    fn two_batteries_are_one_charge_by_what_each_can_hold() {
        let first: (&str, &[(&str, &str)]) = (
            "BAT0",
            &[
                ("type", "Battery"),
                ("capacity", "100"),
                ("status", "Not charging"),
                ("energy_now", "20000000"),
                ("energy_full", "20000000"),
            ],
        );
        let second: (&str, &[(&str, &str)]) = (
            "BAT1",
            &[
                ("type", "Battery"),
                ("capacity", "50"),
                ("status", "Discharging"),
                ("energy_now", "30000000"),
                ("energy_full", "60000000"),
            ],
        );
        let told = |percent| {
            Some(Battery {
                percent,
                plugged: Some(false),
            })
        };
        assert_eq!(read(&[first, second]), told(Some(62)));
        // Counted differently: no made-up charge.
        let other: (&str, &[(&str, &str)]) = (
            "BAT1",
            &[
                ("type", "Battery"),
                ("status", "Discharging"),
                ("charge_now", "1000"),
                ("charge_full", "2000"),
            ],
        );
        assert_eq!(read(&[first, other]), told(None));
    }
}
