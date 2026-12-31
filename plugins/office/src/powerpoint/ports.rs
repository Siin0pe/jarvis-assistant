//! The seam between the `PowerPoint` tools and a presentation.

use std::fmt;

use tokio_util::sync::CancellationToken;

use crate::document::{OpenDocument, Selector};
use crate::edit::Occurrences;
use crate::error::OfficeError;

/// One shape of a slide that holds text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shape {
    /// Its position on the slide, 1-based, as `pptx.read` lists it.
    pub(crate) index: i32,
    /// Its text, empty for an empty placeholder.
    pub(crate) text: String,
}

/// One slide's text, shape by shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Slide {
    /// Its number in the presentation, 1-based, as `pptx.read` shows it.
    pub(crate) number: i32,
    /// The shapes that hold text, in `PowerPoint`'s order.
    pub(crate) shapes: Vec<Shape>,
}

/// One change `pptx.edit` asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PresentationEdit {
    /// Replaces occurrences of `find` on `slide` with `replace`.
    Replace {
        /// The slide's number.
        slide: i32,
        /// The text to find.
        find: String,
        /// The text that takes its place.
        replace: String,
        /// Which occurrences change.
        which: Occurrences,
    },
    /// Appends `text` to the shape `shape` of `slide`.
    Insert {
        /// The slide's number.
        slide: i32,
        /// The shape's index on the slide, 1-based.
        shape: i32,
        /// The text to add.
        text: String,
    },
}

/// The open presentations a tool may read or change.
pub(crate) trait PowerPoint: fmt::Debug + Send + Sync {
    /// The `PowerPoint` presentations that are open, in its order.
    ///
    /// # Errors
    ///
    /// `OfficeError::Unavailable` on a system without `COM` `PowerPoint`,
    /// `OfficeError::NotRunning` when `PowerPoint` is not started, and
    /// `OfficeError::App` when `PowerPoint` refuses the listing.
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError>;

    /// The text of every slide, or of one when `slide` is given.
    ///
    /// # Errors
    ///
    /// `OfficeError::NoDocument` when nothing matches,
    /// `OfficeError::NoSlide` when the slide does not exist, the errors of
    /// [`PowerPoint::list_open`], and `OfficeError::App` when `PowerPoint`
    /// refuses the read.
    fn read(&self, selector: &Selector, slide: Option<i32>) -> Result<Vec<Slide>, OfficeError>;

    /// Applies one edit, keeping the formatting of the text it touches.
    ///
    /// # Errors
    ///
    /// `OfficeError::NoDocument` when nothing matches,
    /// `OfficeError::NoSlide` when the slide does not exist,
    /// `OfficeError::NotFound` when nothing matches a replacement,
    /// `OfficeError::Invalid` for a shape with no text, the errors of
    /// [`PowerPoint::list_open`], and `OfficeError::Cancelled` when the call
    /// is cancelled before a change.
    fn edit(
        &self,
        selector: &Selector,
        edit: &PresentationEdit,
        cancel: &CancellationToken,
    ) -> Result<String, OfficeError>;
}
