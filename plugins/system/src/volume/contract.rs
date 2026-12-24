//! What the volume commands need from a system (ADR-0014): each system's
//! `SystemVolume` implements it.

use super::level::Volume;
use crate::error::SystemError;

/// Reads and sets the volume of the default output.
pub(super) trait VolumeControl {
    /// The default output's volume.
    ///
    /// # Errors
    ///
    /// The system has no default output, or cannot read it here.
    fn read(&self) -> Result<Volume, SystemError>;

    /// Sets the volume to `level` percent, at most 100, and unmutes the
    /// output when the level is above 0. Gives the volume read back.
    ///
    /// # Errors
    ///
    /// The system cannot set it here.
    fn set(&self, level: u32) -> Result<Volume, SystemError>;
}
