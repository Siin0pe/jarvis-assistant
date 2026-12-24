//! `jarvis.notes`: the notes plugin's MCP server. It keeps what the user asks
//! to note, each a text, the day it was noted and an id (`n1`, `n2`…) never
//! given twice, and lists, searches, reads, changes and removes them
//! (ADR-0139).
//!
//! Its record is `notes.json` under
//! `<data folder>/plugin-data/jarvis.notes/`. Nothing here is logged: a note
//! is the user's own words.
//!
//! ```
//! assert_eq!(jarvis_notes::MAX_NOTES, 500);
//! ```

#![forbid(unsafe_code)]
mod book;
mod error;
mod names;
mod note;
mod server;

pub use error::NotesError;
pub use note::MAX_NOTES;
pub use server::NotesServer;
