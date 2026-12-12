//! The contract every system's adapter keeps (ADR-0014): what [`Child`]
//! needs from the system to start, kill and drop a process with all it
//! started. Each adapter is a type implementing [`System`], in a file per
//! system; this module selects the one of the system being built, as
//! [`Current`]. Leaving out an operation fails that system's build, and a
//! system with no adapter fails with the error of `unsupported.rs`.
//!
//! The trait sits in `contract.rs`, a leaf both this module and each adapter
//! import, so no two modules import each other.
//!
//! [`Child`]: crate::Child

pub(crate) mod contract;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod unsupported;
#[cfg(windows)]
mod windows;

pub(crate) use contract::{Group, System};
#[cfg(target_os = "linux")]
pub(crate) use linux::Linux as Current;
#[cfg(target_os = "macos")]
pub(crate) use macos::MacOs as Current;
#[cfg(windows)]
pub(crate) use windows::Windows as Current;
