//! Linux: what Jarvis needs from it, a file per need.

mod apps;
mod battery;
mod environment;
mod folders;
mod guarded;
mod launcher;
mod network;
mod volume;
mod window;

pub(crate) use apps::SystemApps;
pub(crate) use battery::SystemBattery;
pub(crate) use folders::SystemFolders;
pub(crate) use guarded::SystemGuarded;
pub(crate) use network::SystemNetwork;
pub(crate) use volume::SystemVolume;
pub(crate) use window::SystemWindows;
