//! The computer Jarvis runs on, the same on every system: its battery, its
//! network, its sound volume, its applications, its open windows and its folders.
//!
//! A caller never names a system: it calls the functions below. The system is
//! chosen once, here, for the whole crate. Each one is a folder that
//! implements every trait of `contract.rs` (ADR-0235), so a new need is a
//! trait and a file per system, and a new system is a folder.
//!
//! ```
//! use jarvis_desktop::Level;
//!
//! assert_eq!(Level::new(40).map(Level::percent), Some(40));
//! assert_eq!(Level::new(101), None);
//! ```

mod apps;
mod battery;
mod behind;
mod contract;
mod error;
mod shells;
mod volume;
mod window;

// The one place that chooses the system.
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use self::windows as system;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use self::linux as system;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use self::macos as system;

// Windows and macOS count a volume from 0.0 to 1.0.
#[cfg(any(windows, target_os = "macos"))]
mod scalar;

// Only Windows reads its windows' places so far.
#[cfg(any(windows, test))]
mod area;

use std::path::{Path, PathBuf};

use contract::{
    AppCatalogue as _, BatteryReader as _, FolderOpener as _, GuardedPlaces as _,
    NetworkReader as _, VolumeControl as _, WindowManager as _,
};

pub use apps::{APPS_MAX, App};
pub use battery::Battery;
pub use behind::{hidden_by_jarvis, screen_before_jarvis};
pub use error::DesktopError;
pub use volume::{Level, Volume};
pub use window::{AppName, Arrangement, CloseOutcome, Place, RaiseOutcome, Window};

/// The battery of this computer, `None` without one.
#[must_use]
pub fn read_battery() -> Option<Battery> {
    system::SystemBattery.read()
}

/// Whether the system says the internet is reached, `None` when it does not
/// say. Nothing is sent to find out.
#[must_use]
pub fn online() -> Option<bool> {
    system::SystemNetwork.online()
}

/// The volume of the default output, and whether it is muted.
///
/// # Errors
///
/// The system has no default output, or cannot read it.
pub fn read_volume() -> Result<Volume, DesktopError> {
    system::SystemVolume.read()
}

/// Sets the volume of the default output to `level`, and unmutes it when the
/// level is above 0. Gives the volume read back.
///
/// # Errors
///
/// The system has no default output, or cannot set it.
pub fn set_volume(level: Level) -> Result<Volume, DesktopError> {
    system::SystemVolume.set(level)
}

/// The applications the system's menu shows, sorted, each name once.
///
/// # Errors
///
/// The system lists none.
pub fn applications() -> Result<Vec<App>, DesktopError> {
    system::SystemApps.apps().map(apps::sorted)
}

/// Opens `app`, one of [`applications`]; it lives on when Jarvis ends.
///
/// # Errors
///
/// The system refuses to open it.
pub fn open_application(app: &App) -> Result<(), DesktopError> {
    system::SystemApps
        .open(app)
        .map_err(|source| DesktopError::Io {
            what: format!("{} could not be opened", app.name),
            source,
        })
}

/// The windows the taskbar shows, the front one first.
///
/// # Errors
///
/// The system has no way to list them here yet, or refuses.
pub fn open_windows() -> Result<Vec<Window>, DesktopError> {
    system::SystemWindows.windows()
}

/// Brings `window`, one of [`open_windows`], to the front, restored when it
/// is minimised, and says whether it came.
///
/// # Errors
///
/// The system has no way to raise them here yet.
pub fn raise_window(window: &Window) -> Result<RaiseOutcome, DesktopError> {
    system::SystemWindows.raise(window)
}

/// Puts `window`, one of [`open_windows`], into `arrangement` (ADR-0235).
///
/// # Errors
///
/// The system has no way to place windows here yet, the window was closed,
/// there is only one screen for [`Arrangement::OtherScreen`], or the system
/// refuses.
pub fn place_window(window: &Window, arrangement: Arrangement) -> Result<(), DesktopError> {
    system::SystemWindows.place(window, arrangement)
}

/// Minimises `window`, one of [`open_windows`], to the taskbar (ADR-0235).
///
/// # Errors
///
/// The system has no way to minimise windows here yet, the window was closed,
/// or the system refuses.
pub fn minimize_window(window: &Window) -> Result<(), DesktopError> {
    place_window(window, Arrangement::Minimized)
}

/// Asks `window`, one of [`open_windows`], to close, without killing its
/// application, and waits briefly to see whether it closed (ADR-0235).
///
/// # Errors
///
/// The system has no way to close windows here yet, the window was already
/// closed, or the system refuses.
pub fn close_window(window: &Window) -> Result<CloseOutcome, DesktopError> {
    system::SystemWindows.close(window)
}

/// The folders that hold the system, its programs and the user's keys: a
/// change in one is asked first (ADR-0240).
#[must_use]
pub fn protected_folders() -> Vec<PathBuf> {
    system::SystemGuarded.protected(dirs::home_dir().as_deref())
}

/// The files and folders the system or a shell runs by itself, at the
/// session's start or when a terminal opens: a change to one is asked first
/// (ADR-0240). They may not exist yet; none without a user's folder.
#[must_use]
pub fn startup_places() -> Vec<PathBuf> {
    dirs::home_dir().map_or_default(|home| system::SystemGuarded.startup(&home))
}

/// Opens `folder` in the system's file manager; its window lives on when
/// Jarvis ends. The caller checks that it is a folder: a file would be run by
/// the program for its type.
///
/// # Errors
///
/// The system refuses to open it.
pub fn open_folder(folder: &Path) -> Result<(), DesktopError> {
    system::SystemFolders
        .open(folder)
        .map_err(|source| DesktopError::Io {
            what: format!("{} could not be opened", folder.display()),
            source,
        })
}

#[cfg(test)]
mod startup_tests;
