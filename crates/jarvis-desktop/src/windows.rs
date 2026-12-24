//! Windows: what Jarvis needs from it, a file per need.

mod apps;
mod battery;
mod volume;

pub(crate) use apps::SystemApps;
pub(crate) use battery::SystemBattery;
pub(crate) use volume::SystemVolume;
