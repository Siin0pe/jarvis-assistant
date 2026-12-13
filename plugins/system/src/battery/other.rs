//! The other systems: the battery is not read yet.

use crate::power::Battery;

pub(super) const fn read() -> Option<Battery> {
    None
}
