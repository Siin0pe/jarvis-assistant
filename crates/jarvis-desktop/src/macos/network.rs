//! macOS: not read yet, so the network's state is unknown.

use crate::contract::NetworkReader;

/// The system's network.
pub(crate) struct SystemNetwork;

impl NetworkReader for SystemNetwork {
    fn online(&self) -> Option<bool> {
        None
    }
}
