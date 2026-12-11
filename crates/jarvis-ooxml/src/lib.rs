//! OOXML packages and Word documents for Jarvis's plugins: the ZIP container,
//! a small XML tree, a `.docx` read page by page, and a new sheet.
//!
//! The office plugin edits a closed `.docx` with it (JAR-28); the study plugin
//! reads course files and writes a revision sheet (JAR-33).
//!
//! ```
//! assert_eq!(jarvis_ooxml::MAX_PART_BYTES, 64 * 1024 * 1024);
//! ```

#![forbid(unsafe_code)]
pub mod docx;
mod error;
#[cfg(any(test, feature = "test-fixtures"))]
pub mod fixture;
pub mod package;
pub mod xml;

pub use docx::{Block, Page};
pub use error::Error;
pub use package::{MAX_PART_BYTES, Package};
