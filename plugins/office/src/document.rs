//! An open Office document as every application's tools see it.

use std::path::Path;

/// The Office application a document is open in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    /// Microsoft Word.
    Word,
    /// Microsoft `PowerPoint`.
    PowerPoint,
    /// Microsoft Excel.
    Excel,
}

impl Kind {
    /// The application's name, as the model reads it in a listing.
    #[must_use]
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Word => "Word",
            Self::PowerPoint => "PowerPoint",
            Self::Excel => "Excel",
        }
    }
}

/// One Office document that is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpenDocument {
    /// The application it is open in.
    pub(crate) kind: Kind,
    /// The name the application shows for it, for example `Rapport.docx`.
    pub(crate) name: String,
    /// Its full path; empty for a document that was never saved.
    pub(crate) path: String,
}

/// How a tool names the document it acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Selector {
    /// The name the application shows for the document.
    Name(String),
    /// The document's full path.
    Path(String),
}

impl Selector {
    /// Reads the `document` argument: an absolute path is a path, anything
    /// else is a name.
    #[must_use]
    pub(crate) fn parse(document: String) -> Self {
        if Path::new(&document).is_absolute() {
            Self::Path(document)
        } else {
            Self::Name(document)
        }
    }

    /// How the refusal names the document the model asked for.
    #[must_use]
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Name(name) => format!("the window {name:?}"),
            Self::Path(path) => format!("the path {path:?}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, Selector};

    #[test]
    fn a_window_name_stays_a_name() {
        assert_eq!(
            Selector::parse("Rapport.docx".to_owned()),
            Selector::Name("Rapport.docx".to_owned())
        );
        assert_eq!(
            Selector::parse("Brouillon".to_owned()),
            Selector::Name("Brouillon".to_owned())
        );
    }

    #[test]
    fn an_absolute_path_is_a_path() {
        let path = if cfg!(windows) {
            r"C:\Documents\Rapport.docx"
        } else {
            "/home/lea/Documents/Rapport.docx"
        };
        assert_eq!(
            Selector::parse(path.to_owned()),
            Selector::Path(path.to_owned())
        );
    }

    #[test]
    fn every_application_has_its_name() {
        assert_eq!(Kind::Word.name(), "Word");
        assert_eq!(Kind::PowerPoint.name(), "PowerPoint");
        assert_eq!(Kind::Excel.name(), "Excel");
    }
}
