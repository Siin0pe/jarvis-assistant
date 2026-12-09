//! The seam between the tools and Word.

use std::fmt;
use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::edit::EditPlan;
use crate::error::OfficeError;

/// One Word document that is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpenDocument {
    /// The name Word shows for it, for example `Rapport.docx`.
    pub(crate) name: String,
    /// Its full path; empty for a document that was never saved.
    pub(crate) path: String,
}

/// How a tool names the document it acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Selector {
    /// The name Word shows for the document.
    Name(String),
    /// The document's full path.
    Path(String),
}

impl Selector {
    /// Reads the `document` argument: an absolute path is a path, anything
    /// else is a name.
    #[must_use]
    pub(crate) fn parse(document: &str) -> Self {
        if Path::new(document).is_absolute() {
            Self::Path(document.to_owned())
        } else {
            Self::Name(document.to_owned())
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

/// The open documents a tool may read or change.
pub(crate) trait Word: fmt::Debug + Send + Sync {
    /// The Word documents that are open, in Word's order.
    ///
    /// # Errors
    ///
    /// `OfficeError::Unavailable` on a system without `COM` Word,
    /// `OfficeError::WordNotRunning` when Word is not started, and
    /// `OfficeError::Word` when Word refuses the listing.
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError>;

    /// The whole text of one open document.
    ///
    /// # Errors
    ///
    /// `OfficeError::NoDocument` when nothing matches, the errors of
    /// [`Word::list_open`], and `OfficeError::Word` when Word refuses the
    /// read.
    fn read(&self, selector: &Selector) -> Result<String, OfficeError>;

    /// Applies `plan` to one open document with Track Changes forced on, then
    /// restores the setting the document had.
    ///
    /// # Errors
    ///
    /// `OfficeError::NoDocument` when nothing matches, the errors of
    /// [`Word::list_open`], the plan's own refusal, and the restoration's.
    fn edit(
        &self,
        selector: &Selector,
        plan: &EditPlan,
        cancel: &CancellationToken,
    ) -> Result<Vec<String>, OfficeError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_name_stays_a_name() {
        assert_eq!(
            Selector::parse("Rapport.docx"),
            Selector::Name("Rapport.docx".to_owned())
        );
        assert_eq!(
            Selector::parse("Brouillon"),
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
        assert_eq!(Selector::parse(path), Selector::Path(path.to_owned()));
    }
}
