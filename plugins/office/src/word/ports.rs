//! The seam between the Word tools and Word.

use std::fmt;

use tokio_util::sync::CancellationToken;

use crate::document::{OpenDocument, Selector};
use crate::edit::EditPlan;
use crate::error::OfficeError;

/// The open documents a Word tool may read or change.
pub(crate) trait Word: fmt::Debug + Send + Sync {
    /// The Word documents that are open, in Word's order.
    ///
    /// # Errors
    ///
    /// `OfficeError::Unavailable` on a system without `COM` Word,
    /// `OfficeError::NotRunning` when Word is not started, and
    /// `OfficeError::App` when Word refuses the listing.
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError>;

    /// The whole text of one open document.
    ///
    /// # Errors
    ///
    /// `OfficeError::NoDocument` when nothing matches, the errors of
    /// [`Word::list_open`], and `OfficeError::App` when Word refuses the read.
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
