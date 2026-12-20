//! The other systems: the volume is not reached yet.

use super::level::Volume;
use crate::error::SystemError;

pub(super) const fn read() -> Result<Volume, SystemError> {
    Err(SystemError::Unavailable("the volume"))
}

pub(super) const fn set(_level: u32) -> Result<Volume, SystemError> {
    Err(SystemError::Unavailable("the volume"))
}
