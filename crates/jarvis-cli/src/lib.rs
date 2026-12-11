//! The `jarvis` command-line client: `status`, `ask`, `pause` and `stop`
//! through the core's local pipe (EF-16, spec §6.7).
//!
//! The transport is a Windows named pipe, and a Unix domain socket on
//! Linux and macOS ([`transport`]); [`Session`] speaks the protocol's
//! [`PipeFrame`](jarvis_protocol::PipeFrame) and reloads the core's state
//! when the bus's events have a gap (ADR-0027).
//!
//! ```no_run
//! # async fn example() -> anyhow::Result<()> {
//! let stream = jarvis_cli::transport::connect().await?;
//! let mut session = jarvis_cli::Session::open(stream).await?;
//! let state = jarvis_cli::commands::status(&mut session).await?;
//! assert!(!state.is_empty());
//! # Ok(())
//! # }
//! ```
//!
//! The example's `async fn` is never called: connecting is what it shows.

#![forbid(unsafe_code)]
mod client;
pub mod commands;
pub mod transport;

pub use client::Session;
