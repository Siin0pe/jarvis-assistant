//! Linux: the open windows, a follow-up: not read or changed yet, and said so.

use crate::contract::WindowManager;
use crate::error::DesktopError;
use crate::window::{Arrangement, CloseOutcome, RaiseOutcome, Window};

/// What is missing here when listing or raising.
const WINDOWS: &str = "the list of open windows";

/// What is missing here when placing, minimizing or closing.
const ACTIONS: &str = "moving or closing windows";

/// The system's windows.
pub(crate) struct SystemWindows;

impl WindowManager for SystemWindows {
    fn windows(&self) -> Result<Vec<Window>, DesktopError> {
        Err(DesktopError::Unavailable(WINDOWS))
    }

    fn raise(&self, _window: &Window) -> Result<RaiseOutcome, DesktopError> {
        Err(DesktopError::Unavailable(WINDOWS))
    }

    fn place(&self, _window: &Window, _arrangement: Arrangement) -> Result<(), DesktopError> {
        Err(DesktopError::Unavailable(ACTIONS))
    }

    fn close(&self, _window: &Window) -> Result<CloseOutcome, DesktopError> {
        Err(DesktopError::Unavailable(ACTIONS))
    }
}
