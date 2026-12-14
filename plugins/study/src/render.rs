//! A [`Document`](crate::document::Document) rendered in each format: the
//! plugin's HTML template, the same design printed to PDF pages, a Word
//! document and a Markdown file.

pub(crate) mod code;
pub(crate) mod docx;
pub(crate) mod html;
pub(crate) mod markdown;
pub(crate) mod pdf;
