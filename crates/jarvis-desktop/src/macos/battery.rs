//! macOS: the internal battery among the power sources `IOKit` lists.

#![expect(
    unsafe_code,
    reason = "IOKit's power sources are C functions, and Core Foundation collections do not say what they hold; starship-battery's ISC license is not allowed here (JAR-529)"
)]

use std::ffi::CStr;

use objc2_core_foundation::{
    CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, ConcreteType,
};
use objc2_io_kit::{
    IOPSCopyPowerSourcesInfo, IOPSCopyPowerSourcesList, IOPSGetPowerSourceDescription,
    kIOPSACPowerValue, kIOPSBatteryPowerValue, kIOPSCurrentCapacityKey, kIOPSInternalBatteryType,
    kIOPSMaxCapacityKey, kIOPSPowerSourceStateKey, kIOPSTypeKey,
};

use crate::battery::Battery;
use crate::contract::BatteryReader;

/// The system's battery.
pub(crate) struct SystemBattery;

impl BatteryReader for SystemBattery {
    fn read(&self) -> Option<Battery> {
        let info = IOPSCopyPowerSourcesInfo()?;
        // SAFETY: `info` is the blob `IOPSCopyPowerSourcesInfo` gave.
        let sources = unsafe { IOPSCopyPowerSourcesList(Some(&info)) }?;
        // SAFETY: IOKit documents the list as an array of `CFTypeRef`.
        let sources: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(sources) };
        sources
            .iter()
            .filter_map(|source| Source::of(&info, &source))
            .find(|source| source.is(kIOPSTypeKey, kIOPSInternalBatteryType))
            .map(|source| source.battery())
    }
}

/// What the system says of one power source.
struct Source(CFRetained<CFDictionary<CFString, CFType>>);

impl Source {
    fn of(info: &CFType, source: &CFType) -> Option<Self> {
        // SAFETY: `source` comes from the list of this very `info`.
        let told = unsafe { IOPSGetPowerSourceDescription(Some(info), Some(source)) }?;
        // SAFETY: IOKit documents the description's keys as strings; its
        // values are only read as what `downcast` finds them to be.
        Some(Self(unsafe { CFRetained::cast_unchecked(told) }))
    }

    fn value<T: ConcreteType>(&self, key: &CStr) -> Option<CFRetained<T>> {
        let key = CFString::from_str(key.to_str().ok()?);
        self.0.get(&key)?.downcast().ok()
    }

    /// Whether the text under `key` is `wanted`.
    fn is(&self, key: &CStr, wanted: &CStr) -> bool {
        self.value::<CFString>(key).is_some_and(|text| {
            wanted
                .to_str()
                .is_ok_and(|wanted| text.to_string() == wanted)
        })
    }

    fn number(&self, key: &CStr) -> Option<i64> {
        self.value::<CFNumber>(key)?.as_i64()
    }

    fn battery(&self) -> Battery {
        let plugged = if self.is(kIOPSPowerSourceStateKey, kIOPSACPowerValue) {
            Some(true)
        } else if self.is(kIOPSPowerSourceStateKey, kIOPSBatteryPowerValue) {
            Some(false)
        } else {
            None
        };
        let percent = self
            .number(kIOPSCurrentCapacityKey)
            .zip(self.number(kIOPSMaxCapacityKey))
            .and_then(|(current, max)| percent(current, max));
        Battery { percent, plugged }
    }
}

/// `current` out of `max` in percent, `None` when they make no charge.
fn percent(current: i64, max: i64) -> Option<u8> {
    let percent = current.checked_mul(100)?.checked_div(max)?;
    u8::try_from(percent).ok().filter(|percent| *percent <= 100)
}

#[cfg(test)]
mod tests {
    use super::percent;

    #[test]
    fn a_charge_is_a_share_of_the_capacity_or_nothing() {
        assert_eq!(percent(42, 100), Some(42));
        assert_eq!(percent(2_500, 5_000), Some(50));
        assert_eq!(percent(1, 0), None);
        assert_eq!(percent(-1, 100), None);
        assert_eq!(percent(101, 100), None);
    }
}
