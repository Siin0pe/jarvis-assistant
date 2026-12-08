//! The two windows' labels, and how a hidden main window comes back: what
//! the window rules and the hidden start share.

/// The main window's label.
pub(crate) const MAIN_WINDOW: &str = "main";
/// The reduced window's label.
pub(crate) const ORB_WINDOW: &str = "orb";

/// How a hidden Jarvis is brought back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WayBack {
    /// By its icon in the notification area.
    Tray,
    /// By nothing: the icon could not be installed.
    None,
}
