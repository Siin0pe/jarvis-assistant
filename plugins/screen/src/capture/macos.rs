//! macOS screen capture, a follow-up (JAR-25): `ScreenCaptureKit` and its
//! permission are not implemented yet, and the tool says so instead of
//! guessing.

use super::ports::Capturer;
use crate::frame::{CaptureError, Frame};

/// macOS's capturer, which refuses every call until the port exists.
#[derive(Debug)]
pub(crate) struct SystemCapturer;

impl Capturer for SystemCapturer {
    fn capture(&self) -> Result<Frame, CaptureError> {
        Err(CaptureError::Unavailable("macOS"))
    }
}
