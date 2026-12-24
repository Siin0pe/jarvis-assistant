//! What the tool needs from a screen: a trait, its error, and the system's
//! implementation.

mod ports;

// Windows alone captures so far.
#[cfg(any(windows, test))]
mod behind;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

pub(crate) use ports::{Capturer, Shot};

#[cfg(target_os = "linux")]
pub(crate) use linux::SystemCapturer;
#[cfg(target_os = "macos")]
pub(crate) use macos::SystemCapturer;
#[cfg(windows)]
pub(crate) use windows::SystemCapturer;
