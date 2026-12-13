//! The sound's volume of the default output, read and set.

use crate::error::SystemError;

// One module per system (ADR-0014).
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use self::windows as system;

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
use self::other as system;

/// The highest volume, in percent.
const LEVEL_MAX: u32 = 100;

/// The volume of the default output, and whether it is muted.
///
/// # Errors
///
/// The system has no default output, or cannot read it here.
pub fn read_volume() -> Result<String, SystemError> {
    let (level, muted) = system::read()?;
    Ok(said(level, muted))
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
    let (level, muted) = system::set(level)?;
    Ok(said(level, muted))
}

/// The volume as the model reads it.
fn said(level: u32, muted: bool) -> String {
    if muted {
        format!("The volume is {level} %, muted.")
    } else {
        format!("The volume is {level} %.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_over_100_is_refused_before_the_system_is_asked() {
        assert!(matches!(set_volume(101), Err(SystemError::BadLevel(101))));
        assert_eq!(said(40, true), "The volume is 40 %, muted.");
    }
}
