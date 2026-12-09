//! `jarvis.study` (JAR-33, EF-23, spec §6.4.5): reads a course file page by
//! page and writes the revision sheet the model composed, as a Word `.docx`.
//!
//! `study.read_course` returns the text of a PDF, Word or `PowerPoint` file with
//! its source pages or slides; `study.write_sheet` writes the model's sheet
//! through the OOXML code of `jarvis-ooxml`, the crate the office plugin edits
//! closed `.docx` files with. Every path comes from the permission gate, which
//! declares and checks it in the manifest; the server validates it again.
//!
//! ```
//! assert_eq!(jarvis_study::MAX_TEXT_BYTES, 256 * 1024);
//! ```

mod course;
mod error;
mod server;
mod sheet;

pub use course::{Course, Kind, MAX_TEXT_BYTES, Page};
pub use error::StudyError;
pub use server::{READ_COURSE, StudyServer, WRITE_SHEET};
pub use sheet::{MAX_SHEET_BYTES, MAX_TITLE_CHARS};
