//! `OOXML` editing, for a document that is not open in Office: `.docx` files
//! are read and changed as a ZIP package of XML parts.

pub(crate) mod docx;
pub(crate) mod package;
mod xml;

#[cfg(test)]
pub(crate) mod fixture;
