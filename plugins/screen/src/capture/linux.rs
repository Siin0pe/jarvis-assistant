//! Linux screen capture, a follow-up: the X11 grab and the `PipeWire`
//! portal are not implemented yet, and the tool says so instead of guessing.

use super::ports::{Capturer, Shot};
use crate::frame::CaptureError;
use crate::screens::Display;
use tokio_util::sync::CancellationToken;

/// Linux's capturer, which refuses every call until the port exists.
#[derive(Debug)]
pub(crate) struct SystemCapturer;

impl Capturer for SystemCapturer {
    fn screens(&self) -> Result<Vec<Display>, CaptureError> {
        Err(CaptureError::Unavailable("Linux"))
    }

    fn capture(
        &self,
        _screen: &Display,
        _cancel: &CancellationToken,
    ) -> Result<Shot, CaptureError> {
        Err(CaptureError::Unavailable("Linux"))
    }
}
