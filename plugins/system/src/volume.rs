//! The volume commands: what the model asks for, and what it reads.

use jarvis_desktop::Level;

use crate::error::SystemError;

/// The volume of the default output, and whether it is muted.
///
/// # Errors
///
/// The system has no default output, or cannot read it.
pub fn read_volume() -> Result<String, SystemError> {
    let volume = jarvis_desktop::read_volume()?;
    Ok(format!("The volume is {volume}."))
}

/// Sets the volume of the default output to `level` percent, and unmutes
/// it when the level is above 0.
///
/// # Errors
///
/// The level is over 100, or the system cannot set it.
pub fn set_volume(level: u32) -> Result<String, SystemError> {
    let level = Level::new(level).ok_or(SystemError::BadLevel(level))?;
    let volume = jarvis_desktop::set_volume(level)?;
    Ok(format!("The volume is {volume}."))
}

#[cfg(test)]
mod tests {
    use super::{SystemError, set_volume};

    #[test]
    fn a_level_over_100_is_refused_before_the_system_is_asked() {
        assert!(matches!(set_volume(101), Err(SystemError::BadLevel(101))));
    }
}
