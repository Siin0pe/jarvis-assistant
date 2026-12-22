//! What the `PowerPoint` tools need from a presentation: a trait, its types,
//! and the system's implementation. The trait keeps tests away from `COM`.

mod ports;

#[cfg(not(windows))]
mod unsupported;
#[cfg(windows)]
mod windows;

pub(crate) use ports::{PowerPoint, PresentationEdit, Shape, Slide};

#[cfg(not(windows))]
pub(crate) use unsupported::SystemPowerPoint;
#[cfg(windows)]
pub(crate) use windows::SystemPowerPoint;
