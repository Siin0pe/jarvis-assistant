//! What the tools need from Word: a trait, its types, and the system's
//! implementation. The trait keeps tests and the tools away from `COM`.

pub(crate) mod ports;

#[cfg(not(windows))]
mod unsupported;
#[cfg(windows)]
mod windows;

pub(crate) use ports::{OpenDocument, Selector, Word};

#[cfg(not(windows))]
pub(crate) use unsupported::SystemWord;
#[cfg(windows)]
pub(crate) use windows::SystemWord;
