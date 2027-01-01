//! Windows: what Jarvis needs from it, a file per need.

mod apartment;
mod apps;
mod battery;
mod folders;
mod guarded;
mod network;
mod store;
mod volume;
mod window;

pub(crate) use apps::SystemApps;
pub(crate) use battery::SystemBattery;
pub(crate) use folders::SystemFolders;
pub(crate) use guarded::SystemGuarded;
pub(crate) use network::SystemNetwork;
pub(crate) use volume::SystemVolume;
pub(crate) use window::SystemWindows;
