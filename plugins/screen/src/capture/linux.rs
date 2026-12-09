//! Linux screen capture, a follow-up (JAR-25): the X11 grab and the `PipeWire`
//! portal are not implemented yet, and the tool says so instead of guessing.

use super::ports::Capturer;
use crate::frame::{CaptureError, Frame};
use tokio_util::sync::CancellationToken;

/// Linux's capturer, which refuses every call until the port exists.
#[derive(Debug)]
pub(crate) struct SystemCapturer;

impl Capturer for SystemCapturer {
    fn capture(&self, _cancel: &CancellationToken) -> Result<Frame, CaptureError> {
        Err(CaptureError::Unavailable("Linux"))
    }
}
