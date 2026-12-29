//! What Jarvis needs from a system (ADR-0014), a trait per need: each
//! system's folder implements all of them, or the build fails there.

use std::io;
use std::path::Path;

use crate::apps::App;
use crate::battery::Battery;
use crate::error::DesktopError;
use crate::volume::{Level, Volume};
use crate::window::{Arrangement, CloseOutcome, RaiseOutcome, Window};

/// Reads the computer's battery.
pub(crate) trait BatteryReader {
    /// The battery, `None` without one or where it is not read.
    fn read(&self) -> Option<Battery>;
}

/// Reads and sets the volume of the default output.
pub(crate) trait VolumeControl {
    /// The default output's volume.
    ///
    /// # Errors
    ///
    /// The system has no default output, or cannot read it.
    fn read(&self) -> Result<Volume, DesktopError>;

    /// Sets the volume to `level`, and unmutes the output when the level is
    /// above 0. Gives the volume read back.
    ///
    /// # Errors
    ///
    /// The system has no default output, or cannot set it.
    fn set(&self, level: Level) -> Result<Volume, DesktopError>;
}

/// Lists the applications the system's menu shows, and opens them.
pub(crate) trait AppCatalogue {
    /// The applications, in any order; of two of one name, the first is the
    /// one to keep.
    ///
    /// # Errors
    ///
    /// The system lists none.
    fn apps(&self) -> Result<Vec<App>, DesktopError>;

    /// Opens `app`, which lives on when Jarvis ends.
    ///
    /// # Errors
    ///
    /// The system refuses to open it.
    fn open(&self, app: &App) -> io::Result<()> {
        open::that_detached(&app.shortcut)
    }
}

/// Shows a folder in the system's file manager.
pub(crate) trait FolderOpener {
    /// Opens `folder`; its window lives on when Jarvis ends.
    ///
    /// # Errors
    ///
    /// The system refuses to open it.
    fn open(&self, folder: &Path) -> io::Result<()> {
        open::that_detached(folder)
    }
}

/// Lists the windows the user has open, brings one to the front, places it, or
/// asks it to close.
pub(crate) trait WindowManager {
    /// The windows the taskbar shows, the front one first.
    ///
    /// # Errors
    ///
    /// The system has no way to list them here yet, or refuses.
    fn windows(&self) -> Result<Vec<Window>, DesktopError>;

    /// Brings `window` to the front, restored when it is minimized, and says
    /// whether it came.
    ///
    /// # Errors
    ///
    /// The system has no way to raise them here yet.
    fn raise(&self, window: &Window) -> Result<RaiseOutcome, DesktopError>;

    /// Puts `window` into `arrangement` (ADR-0149).
    ///
    /// # Errors
    ///
    /// The system has no way to move windows here yet, the window was closed,
    /// there is only one screen for [`Arrangement::OtherScreen`], or the
    /// system refuses.
    fn place(&self, window: &Window, arrangement: Arrangement) -> Result<(), DesktopError>;

    /// Asks `window` to close, without killing its application (ADR-0149).
    ///
    /// # Errors
    ///
    /// The system has no way to close windows here yet, the window was already
    /// closed, or the system refuses.
    fn close(&self, window: &Window) -> Result<CloseOutcome, DesktopError>;
}
