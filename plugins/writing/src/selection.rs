//! The seam between the tools and the application that has the focus.

mod ports;
pub(crate) mod text;

#[cfg(not(windows))]
mod unsupported;
#[cfg(windows)]
mod windows;

pub use ports::{Selection, Window};
#[cfg(not(windows))]
pub use unsupported::SystemSelection;
#[cfg(windows)]
pub use windows::SystemSelection;
