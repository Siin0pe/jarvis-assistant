//! Windows: what Jarvis needs from it, a file per need.

mod apps;
mod battery;
mod folders;
mod volume;

pub(crate) use apps::SystemApps;
pub(crate) use battery::SystemBattery;
pub(crate) use folders::SystemFolders;
pub(crate) use volume::SystemVolume;
