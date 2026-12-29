//! What the user means by « the screen » while they talk to Jarvis: its own
//! window has the focus then, and often hides everything else.

use crate::window::Window;

/// The window Jarvis hides on `screen`: the first one behind Jarvis's, when
/// Jarvis's is in front there and covers it. `None` when something else is
/// visible on that screen, which a capture of the screen shows. `windows` go
/// from the front to the back.
#[must_use]
pub fn hidden_by_jarvis(windows: &[Window], screen: usize) -> Option<&Window> {
    let mut there = windows
        .iter()
        .filter(|window| window.is_on(screen))
        .skip_while(|window| window.is_jarvis() && !window.covers_its_screen());
    if !there.next().is_some_and(Window::is_jarvis) {
        return None;
    }
    there.find(|window| !window.is_jarvis())
}

/// The screen of the window the user worked in before turning to Jarvis,
/// when `focused`, the window that has the focus, is Jarvis's; `None` when
/// it is not, or when Jarvis is alone. A pinned window is in front whether
/// it was used or not, so it counts only when there is no other.
#[must_use]
pub fn screen_before_jarvis(windows: &[Window], focused: usize) -> Option<usize> {
    windows
        .iter()
        .find(|window| window.id == focused)
        .filter(|window| window.is_jarvis())?;
    let front = |pinned: bool| {
        windows
            .iter()
            .filter(|window| !window.is_jarvis() && window.pinned == pinned)
            .find_map(Window::screen)
    };
    front(false).or_else(|| front(true))
}

#[cfg(test)]
mod tests {
    use super::{Window, hidden_by_jarvis, screen_before_jarvis};
    use crate::window::{AppName, Place};

    const JARVIS: &str = "jarvis-shell";

    /// A window of `program` on `screen`, minimized without one.
    fn window(id: usize, program: &str, screen: Option<usize>, covers: bool) -> Window {
        Window {
            id,
            app: AppName::Program(program.to_owned()),
            described: None,
            program: program.to_owned(),
            title: program.to_owned(),
            place: screen.map_or(Place::Minimized, |screen| Place::OnScreen {
                screen,
                covers,
            }),
            pinned: false,
        }
    }

    fn hidden(windows: &[Window], screen: usize) -> Option<usize> {
        hidden_by_jarvis(windows, screen).map(|window| window.id)
    }

    #[test]
    fn the_window_behind_a_covering_jarvis_is_the_one_meant() {
        let windows = [
            window(1, "Jarvis-Shell", Some(1), true),
            window(2, "notes", None, false),
            window(3, "player", Some(2), true),
            window(4, "browser", Some(1), true),
            window(5, "mail", Some(1), true),
        ];
        assert_eq!(hidden(&windows, 1), Some(4));
        assert_eq!(hidden(&windows, 2), None);
        // Jarvis alone: its own window is all there is to see.
        assert_eq!(hidden(&windows[..3], 1), None);
        // Its small window in front of its large one.
        let small = window(6, JARVIS, Some(1), false);
        let two: Vec<Window> = std::iter::once(small).chain(windows).collect();
        assert_eq!(hidden(&two, 1), Some(4));
    }

    #[test]
    fn a_screen_that_shows_something_else_is_captured_as_it_is() {
        let beside = [
            window(1, JARVIS, Some(1), false),
            window(2, "browser", Some(1), true),
        ];
        assert_eq!(hidden(&beside, 1), None);
        let in_front = [
            window(2, "player", Some(1), false),
            window(1, JARVIS, Some(1), true),
            window(3, "browser", Some(1), true),
        ];
        assert_eq!(hidden(&in_front, 1), None);
    }

    #[test]
    fn the_active_screen_is_the_one_used_before_jarvis() {
        let windows = [
            window(1, JARVIS, Some(2), false),
            window(2, "notes", None, false),
            window(3, "browser", Some(1), true),
        ];
        assert_eq!(screen_before_jarvis(&windows, 1), Some(1));
        // Another window has the focus: its screen is the active one.
        assert_eq!(screen_before_jarvis(&windows, 3), None);
        assert_eq!(screen_before_jarvis(&windows[..2], 1), None);
        assert_eq!(screen_before_jarvis(&windows, 9), None);
        // A pinned player, on another screen, is not the one used.
        let player = Window {
            pinned: true,
            ..window(4, "player", Some(3), false)
        };
        let pinned: Vec<Window> = std::iter::once(player).chain(windows).collect();
        assert_eq!(screen_before_jarvis(&pinned, 1), Some(1));
        assert_eq!(screen_before_jarvis(&pinned[..3], 1), Some(3));
    }
}
