//! A window the user has open, whatever the system.

/// A window the taskbar shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    /// The system's number for it, only good while the window is open.
    pub id: usize,
    /// The application it belongs to.
    pub app: AppName,
    /// What its program says of itself, only when the menu names the
    /// application otherwise (« Windows Terminal Host » for « Terminal »).
    pub described: Option<String>,
    /// The name of its program's file, without extension; empty where the
    /// system does not say it.
    pub program: String,
    /// What its title bar says: text of the program, a web page's or a
    /// mail's included.
    pub title: String,
    /// Where it is.
    pub place: Place,
    /// Whether it stays above the others, used or not: a pinned player, the
    /// Task Manager.
    pub pinned: bool,
}

/// What a window's application is called, and who says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppName {
    /// Its program names itself so.
    Program(String),
    /// Only the window's title says it: whoever writes the title, a page or
    /// the sender of a mail included, may have chosen part of it.
    Title(String),
}

impl AppName {
    /// The name, whoever says it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Program(name) | Self::Title(name) => name,
        }
    }
}

/// Jarvis's program, the shell's binary.
const JARVIS: &str = "jarvis-shell";

/// Where a window is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Reduced to the taskbar.
    Minimized,
    /// On a screen, behind other windows or not.
    OnScreen {
        /// The system's number for that screen.
        screen: usize,
        /// Whether it hides nearly all of it, maximized or not.
        covers: bool,
    },
}

/// Where to put an open window (ADR-0149).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrangement {
    /// Reduced to the taskbar.
    Minimized,
    /// Filling the working area of its screen.
    Maximized,
    /// Back to its normal size and place, when minimized or maximized.
    Restored,
    /// The left half of its screen's working area.
    Left,
    /// The right half of its screen's working area.
    Right,
    /// The next screen, keeping its relative place and maximized state.
    OtherScreen,
}

/// Whether a window closed after being asked to (ADR-0149).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseOutcome {
    /// No longer among the open windows of the taskbar.
    Closed,
    /// Still open after the wait: the application may be asking whether to
    /// save unsaved work.
    StillOpen,
    /// Not asked: a dialog of its own is open and has to be answered first.
    Blocked,
}

/// What became of a window asked to come to the front.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaiseOutcome {
    /// It, or a dialog of its own, has the focus.
    InFront,
    /// Still open, and it did not come: the system refused, or a program does
    /// not answer.
    Behind,
    /// Closed or hidden meanwhile: the user no longer has it.
    Gone,
}

impl Window {
    /// Whether it is one of Jarvis's own.
    #[must_use]
    pub fn is_jarvis(&self) -> bool {
        self.program.eq_ignore_ascii_case(JARVIS)
    }

    /// Whether it is on `screen`, minimized windows being on none.
    #[must_use]
    pub fn is_on(&self, screen: usize) -> bool {
        self.screen() == Some(screen)
    }

    /// The screen it is on, `None` when it is minimized.
    #[must_use]
    pub const fn screen(&self) -> Option<usize> {
        match self.place {
            Place::Minimized => None,
            Place::OnScreen { screen, .. } => Some(screen),
        }
    }

    /// Whether it hides nearly all of the screen it is on.
    #[must_use]
    pub const fn covers_its_screen(&self) -> bool {
        matches!(self.place, Place::OnScreen { covers: true, .. })
    }
}

#[cfg(test)]
mod tests {
    use super::JARVIS;

    /// The name compared is the one the shell is built under.
    #[test]
    fn jarvis_is_known_by_its_binary() {
        let shell = include_str!("../../jarvis-shell/src-tauri/Cargo.toml");
        assert!(shell.contains(&format!("name = \"{JARVIS}\"")));
    }
}
