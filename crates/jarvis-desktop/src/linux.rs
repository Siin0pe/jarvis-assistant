//! Linux: what Jarvis needs from it, a file per need.

mod apps;
mod battery;
mod environment;
mod folders;
mod launcher;
mod volume;

pub(crate) use apps::SystemApps;
pub(crate) use battery::SystemBattery;
pub(crate) use folders::SystemFolders;
pub(crate) use volume::SystemVolume;
