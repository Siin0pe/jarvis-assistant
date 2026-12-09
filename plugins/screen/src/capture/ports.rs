//! The screen capture a tool call uses, behind a trait so tests never need a
//! real screen.

use std::fmt;

use tokio_util::sync::CancellationToken;

use crate::frame::{CaptureError, Frame};

/// Takes a screenshot of the primary screen, in RGBA pixels.
pub(crate) trait Capturer: fmt::Debug + Send + Sync {
    /// Captures the whole primary screen.
    ///
    /// `cancel` is the call's token: a capture that waits for a frame stops
    /// and returns [`CaptureError::Cancelled`] once it fires, so a « stop »
    /// does not leave a blocked capture running for its whole limit.
    ///
    /// # Errors
    ///
    /// [`CaptureError`] when the system cannot take the screenshot or the
    /// frame cannot be read, and [`CaptureError::Cancelled`] when the call
    /// was cancelled.
    fn capture(&self, cancel: &CancellationToken) -> Result<Frame, CaptureError>;
}
