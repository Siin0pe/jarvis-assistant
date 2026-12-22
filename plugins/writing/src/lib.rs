//! `jarvis.writing` (spec §6.4.4, EF-22): the writing plugin's MCP
//! server.
//!
//! The model reads the text the user selected with `writing.get_selection`,
//! writes a corrected, rewritten, shortened or retoned version, and puts it in
//! place with `writing.replace_selection`. The plugin does not correct
//! anything itself: it only reaches the selection of the application that has
//! the focus, through UI Automation on Windows and through the clipboard as a
//! fallback, which it saves and puts back afterwards. Linux and macOS answer
//! « unavailable on this system » until their port exists.
//!
//! ```
//! let _server = jarvis_writing::WritingServer::system();
//! ```

#![forbid(unsafe_code)]

mod error;
mod selection;
mod server;

pub use error::WritingError;
pub use selection::{Selection, SystemSelection, Window};
pub use server::WritingServer;
