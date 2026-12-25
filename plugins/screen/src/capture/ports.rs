//! The screen capture a tool call uses, behind a trait so tests never need a
//! real screen.

use std::fmt;

use tokio_util::sync::CancellationToken;

use crate::frame::{CaptureError, Frame};
use crate::screens::Display;

/// What a capture of a screen gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shot {
    /// Its pixels.
    pub(crate) frame: Frame,
    /// The application whose window the pixels show in the screen's place:
    /// the one Jarvis's own window hides. `None` for the screen as it is.
    pub(crate) behind_jarvis: Option<String>,
}

/// Lists the screens and takes a screenshot of one, in RGBA pixels.
pub(crate) trait Capturer: fmt::Debug + Send + Sync {
    /// The connected screens, in the system's order.
    ///
    /// # Errors
    ///
    /// [`CaptureError`] when the system cannot list its screens.
    fn screens(&self) -> Result<Vec<Display>, CaptureError>;

    /// Captures the whole of `screen`, one of [`Capturer::screens`], or the
    /// window behind Jarvis's when Jarvis hides that screen.
    ///
    /// `cancel` is the call's token: a capture that waits for a frame stops
    /// and returns `CaptureError::Cancelled` once it fires, so a « stop »
    /// does not leave a blocked capture running for its whole limit.
    ///
    /// # Errors
    ///
    /// [`CaptureError`] when the system cannot take the screenshot or the
    /// frame cannot be read, and `CaptureError::Cancelled` when the call
    /// was cancelled.
    fn capture(&self, screen: &Display, cancel: &CancellationToken) -> Result<Shot, CaptureError>;
}
