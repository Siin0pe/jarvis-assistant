//! When the main window, created hidden, first appears: once its
//! page has loaded and the start has decided to show it, whichever comes
//! last. Shown before its page, `WebView2` paints its own white background
//! over the screen, then the HUD's dark one replaces it. Tauri's guide does
//! the same (« Splashscreen »: the main window is created hidden and Rust
//! shows it when the application is ready).
//!
//! A leaf: what to do, not how; the application calls
//! [`super::bring_back`] when a step says so.

use parking_lot::Mutex;

/// What the start decided for the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AtStart {
    /// Show it: a start by hand, or a start with no window and no icon in
    /// the notification area to bring it back (`Opening::main_window`).
    Show,
    /// Keep it hidden: the orb or the notification area brings it back.
    StayHidden,
}

/// The main window's first appearance, shared by the start and the page
/// load, which may come in either order.
#[derive(Debug, Default)]
pub(crate) struct Reveal(Mutex<Progress>);

/// What is known of the first appearance so far.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Progress {
    /// The start's decision, once made.
    decided: Option<AtStart>,
    /// How far the main window's page and its appearance are.
    stage: Stage,
}

/// The main window's first appearance, in order. `Shown` is final: the window
/// appears once, never again on a later load (a reload must not bring back a
/// window the user hid), and it cannot be shown before its page loaded.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The page has not finished loading yet.
    #[default]
    Loading,
    /// The page has finished loading once; the window is not shown yet.
    Loaded,
    /// The window was shown.
    Shown,
}

impl Reveal {
    /// Records the start's decision; `true` when the window must be shown
    /// now, its page being already loaded.
    pub(crate) fn decided(&self, at_start: AtStart) -> bool {
        let mut progress = self.0.lock();
        progress.decided = Some(at_start);
        progress.step()
    }

    /// Records that the main window's page finished loading; `true` when
    /// the window must be shown now, the start having decided so.
    pub(crate) fn loaded(&self) -> bool {
        let mut progress = self.0.lock();
        if progress.stage == Stage::Loading {
            progress.stage = Stage::Loaded;
        }
        progress.step()
    }
}

impl Progress {
    /// Whether the window is to be shown now, marked shown if so.
    fn step(&mut self) -> bool {
        let due = self.stage == Stage::Loaded && self.decided == Some(AtStart::Show);
        if due {
            self.stage = Stage::Shown;
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::{AtStart, Reveal};

    #[test]
    fn a_page_loaded_before_the_decision_shows_at_the_decision() {
        let reveal = Reveal::default();
        assert!(!reveal.loaded(), "no decision yet");
        assert!(reveal.decided(AtStart::Show));
    }

    #[test]
    fn a_decision_before_the_page_shows_when_it_loads() {
        let reveal = Reveal::default();
        assert!(!reveal.decided(AtStart::Show), "the page is still white");
        assert!(reveal.loaded());
    }

    #[test]
    fn a_hidden_start_never_shows_whatever_the_order() {
        let first = Reveal::default();
        assert!(!first.decided(AtStart::StayHidden));
        assert!(!first.loaded());

        let second = Reveal::default();
        assert!(!second.loaded());
        assert!(!second.decided(AtStart::StayHidden));
    }

    #[test]
    fn the_window_appears_once_not_at_each_reload() {
        let reveal = Reveal::default();
        assert!(!reveal.decided(AtStart::Show));
        assert!(reveal.loaded());
        assert!(
            !reveal.loaded(),
            "a reload must not show a hidden window again"
        );
    }
}
