//! The screen capture a tool call uses, behind a trait so tests never need a
//! real screen.

use std::fmt;

use crate::frame::{CaptureError, Frame};

/// Takes a screenshot of the primary screen, in RGBA pixels.
pub(crate) trait Capturer: fmt::Debug + Send + Sync {
    /// Captures the whole primary screen.
    ///
    /// # Errors
    ///
    /// [`CaptureError`] when the system cannot take the screenshot or the
    /// frame cannot be read.
    fn capture(&self) -> Result<Frame, CaptureError>;
}
