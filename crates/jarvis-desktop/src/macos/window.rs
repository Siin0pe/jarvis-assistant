//! macOS: the open windows, a follow-up: not read yet, and said so.

use crate::contract::WindowManager;
use crate::error::DesktopError;
use crate::window::Window;

/// What is missing here.
const WINDOWS: &str = "the list of open windows";

/// The system's windows.
pub(crate) struct SystemWindows;

impl WindowManager for SystemWindows {
    fn windows(&self) -> Result<Vec<Window>, DesktopError> {
        Err(DesktopError::Unavailable(WINDOWS))
    }

    fn raise(&self, _window: &Window) -> Result<(), DesktopError> {
        Err(DesktopError::Unavailable(WINDOWS))
    }
}
