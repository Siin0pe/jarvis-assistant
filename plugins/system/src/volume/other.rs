//! The other systems: the volume is not reached yet.

use crate::error::SystemError;

pub(super) const fn read() -> Result<(u32, bool), SystemError> {
    Err(SystemError::Unavailable("the volume"))
}

pub(super) const fn set(_level: u32) -> Result<(u32, bool), SystemError> {
    Err(SystemError::Unavailable("the volume"))
}
