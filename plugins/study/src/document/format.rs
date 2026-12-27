//! The file format a document is written in, chosen by the model.

use std::path::Path;

use serde::Deserialize;

use crate::error::StudyError;

/// The file format of a written document: PDF unless the user asks for
/// another.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Format {
    /// A laid-out PDF, the plugin's template printed to pages.
    #[default]
    Pdf,
    /// A Word document.
    Docx,
    /// A Markdown text file.
    Md,
    /// The plugin's HTML page, readable in a browser.
    Html,
}

impl Format {
    /// Every format, in the order the tool's schema lists them.
    pub(crate) const ALL: [Self; 4] = [Self::Pdf, Self::Docx, Self::Md, Self::Html];

    /// The format's name in the tool's arguments, which is also its file
    /// extension.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Docx => "docx",
            Self::Md => "md",
            Self::Html => "html",
        }
    }

    /// The format as the model tells the user of it.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Pdf => "a PDF file",
            Self::Docx => "a Word document",
            Self::Md => "a Markdown file",
            Self::Html => "a web page",
        }
    }

    /// Checks that `path` ends with this format's extension, case ignored.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when it does not, with the path to give
    /// instead.
    pub(crate) fn check_path(self, path: &str) -> Result<(), StudyError> {
        let extension = Path::new(path)
            .extension()
            .and_then(std::ffi::OsStr::to_str);
        if extension.is_some_and(|extension| extension.eq_ignore_ascii_case(self.name())) {
            return Ok(());
        }
        Err(StudyError::Invalid(format!(
            "{path:?} does not end in .{name} but the format is {name:?}: end the path in \
             .{name}, or pass the format its extension names (pdf, docx, md or html)",
            name = self.name()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::{Format, StudyError};

    #[test]
    fn the_path_ends_with_the_format_s_extension() {
        Format::Pdf
            .check_path("/cours/fiche.PDF")
            .expect("the extension matches");
        Format::Md
            .check_path("/cours/fiche.md")
            .expect("the extension matches");
        for (format, path) in [
            (Format::Pdf, "/cours/fiche.docx"),
            (Format::Html, "/cours/fiche"),
            (Format::Docx, "/cours/fiche.pdf"),
        ] {
            let error = format.check_path(path).expect_err("the extension differs");
            assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        }
    }

    #[test]
    fn the_default_format_is_pdf() {
        assert_eq!(Format::default(), Format::Pdf);
        let names: Vec<&str> = Format::ALL.into_iter().map(Format::name).collect();
        assert_eq!(names, ["pdf", "docx", "md", "html"]);
    }
}
