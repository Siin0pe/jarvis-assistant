//! `OOXML` editing, for a document that is not open in Office: `.docx`,
//! `.xlsx` and `.pptx` files are read and changed as a ZIP package of XML parts.
//!
//! The package and the XML tree live in `jarvis-ooxml`, shared with the study
//! plugin; this module keeps the editing rules.

pub(crate) mod docx;
mod path;
pub(crate) mod pptx;
pub(crate) mod xlsx;
