//! The other systems: the volume is not reached yet.

use super::contract::VolumeControl;
use super::level::Volume;
use crate::error::SystemError;

/// The system's volume.
pub(super) struct SystemVolume;

impl VolumeControl for SystemVolume {
    fn read(&self) -> Result<Volume, SystemError> {
        Err(SystemError::Unavailable("the volume"))
    }

    fn set(&self, _level: u32) -> Result<Volume, SystemError> {
        Err(SystemError::Unavailable("the volume"))
    }
}
