//! `OOXML` editing, for a document that is not open in Office: `.docx` files
//! are read and changed as a ZIP package of XML parts.
//!
//! The package and the XML tree live in `jarvis-ooxml`, shared with the study
//! plugin (JAR-33); this module keeps the editing rules.

pub(crate) mod docx;

#[cfg(test)]
pub(crate) mod fixture;
