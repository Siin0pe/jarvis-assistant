//! Which process group a load runs in, so that stopping it stops the workers
//! it started: a module per system, as AGENTS.md asks of OS-specific code.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub(crate) use unix::wrap;
#[cfg(windows)]
pub(crate) use windows::wrap;
