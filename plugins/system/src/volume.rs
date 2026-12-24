//! The sound's volume of the default output, read and set.

use crate::error::SystemError;

mod contract;
mod level;
use contract::VolumeControl;

// One module per system (ADR-0014).
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use self::windows::SystemVolume;

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
use self::other::SystemVolume;

/// The highest volume, in percent.
const LEVEL_MAX: u32 = 100;

/// The volume of the default output, and whether it is muted.
///
/// # Errors
///
/// The system has no default output, or cannot read it here.
pub fn read_volume() -> Result<String, SystemError> {
    Ok(SystemVolume.read()?.said())
}

/// Sets the volume of the default output to `level` percent, and unmutes
/// it when the level is above 0.
///
/// # Errors
///
/// The level is over 100, or the system cannot set it here.
pub fn set_volume(level: u32) -> Result<String, SystemError> {
    if level > LEVEL_MAX {
        return Err(SystemError::BadLevel(level));
    }
    Ok(SystemVolume.set(level)?.said())
}

#[cfg(test)]
mod tests {
    use super::level::Volume;
    use super::*;

    #[test]
    fn a_level_over_100_is_refused_before_the_system_is_asked() {
        assert!(matches!(set_volume(101), Err(SystemError::BadLevel(101))));
        let volume = Volume {
            level: 40,
            muted: true,
        };
        assert_eq!(volume.said(), "The volume is 40 %, muted.");
    }
}
