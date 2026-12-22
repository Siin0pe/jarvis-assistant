//! `OOXML` editing, for a document that is not open in Office: `.docx` and
//! `.xlsx` files are read and changed as a ZIP package of XML parts.
//!
//! The package and the XML tree live in `jarvis-ooxml`, shared with the study
//! plugin; this module keeps the editing rules.

pub(crate) mod docx;
pub(crate) mod xlsx;
