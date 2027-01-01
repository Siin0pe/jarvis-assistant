//! Actions on open windows: placing, minimizing all, and asking one to close
//! (ADR-0235). No answer ever repeats a window's title or application name,
//! since titles come from untrusted web pages or e-mails.

use jarvis_desktop::{Arrangement, CloseOutcome, DesktopError, Place, Window, open_windows};
use serde::Deserialize;

use crate::error::SystemError;
use crate::taskbar::parse_window_id;

/// Where `system.place_window` puts an open window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowPlace {
    /// Reduced to the taskbar.
    Minimized,
    /// Filling its screen's working area.
    Maximized,
    /// Restored to its normal size and place.
    Restored,
    /// The left half of its screen's working area.
    Left,
    /// The right half of its screen's working area.
    Right,
    /// The next connected screen, keeping its relative place.
    OtherScreen,
}

impl WindowPlace {
    /// The desktop arrangement for this tool argument.
    const fn arrangement(self) -> Arrangement {
        match self {
            Self::Minimized => Arrangement::Minimized,
            Self::Maximized => Arrangement::Maximized,
            Self::Restored => Arrangement::Restored,
            Self::Left => Arrangement::Left,
            Self::Right => Arrangement::Right,
            Self::OtherScreen => Arrangement::OtherScreen,
        }
    }

    /// The plain confirmation text, carrying no window title. It says that
    /// Jarvis's own window is not the one changed: the model may take another
    /// for it.
    const fn done_text(self) -> &'static str {
        match self {
            Self::Minimized => {
                "The application's window is minimized. Jarvis's own did not change."
            }
            Self::Maximized => {
                "The application's window is maximized. Jarvis's own did not change."
            }
            Self::Restored => "The application's window is restored. Jarvis's own did not change.",
            Self::Left => {
                "The application's window is on the left half of its screen. Jarvis's own did not change."
            }
            Self::Right => {
                "The application's window is on the right half of its screen. Jarvis's own did not change."
            }
            Self::OtherScreen => {
                "The application's window moved to the other screen. Jarvis's own did not change."
            }
        }
    }
}

/// Moves, minimizes, maximizes or restores the window `id` from
/// `system.programs`.
///
/// # Errors
///
/// `id` is not a current open window (or is Jarvis's own), this system has no
/// way to place windows, there is only one screen for `other_screen`, or the
/// system refuses.
pub fn place_window(id: &str, place: WindowPlace) -> Result<String, SystemError> {
    place_with(id, place, open_windows, jarvis_desktop::place_window)
}

/// Minimizes every open window except Jarvis's own, including windows beyond
/// the 30 `system.programs` lists.
///
/// # Errors
///
/// This system has no way to list or minimize windows, or the system refused
/// every window.
pub fn minimize_all() -> Result<String, SystemError> {
    minimize_all_with(open_windows, jarvis_desktop::minimize_window)
}

/// Asks the window `id` from `system.programs` to close, without killing its
/// application.
///
/// # Errors
///
/// `id` is not a current open window (or is Jarvis's own), this system has no
/// way to close windows, or the system refuses.
pub fn close_window(id: &str) -> Result<String, SystemError> {
    close_with(id, open_windows, jarvis_desktop::close_window)
}

/// Finds `id` among the current `windows`, refusing Jarvis's own windows.
fn find_window<'a>(windows: &'a [Window], id: &str) -> Result<&'a Window, SystemError> {
    // The refusal never repeats `id`: the model may pass a title for one.
    let numeric = parse_window_id(id).ok_or(SystemError::UnknownWindow)?;
    windows
        .iter()
        .find(|window| window.id == numeric && !window.is_jarvis())
        .ok_or(SystemError::UnknownWindow)
}

fn place_with(
    id: &str,
    place: WindowPlace,
    list: impl FnOnce() -> Result<Vec<Window>, DesktopError>,
    apply: impl FnOnce(&Window, Arrangement) -> Result<(), DesktopError>,
) -> Result<String, SystemError> {
    let windows = list()?;
    let window = find_window(&windows, id)?;
    apply(window, place.arrangement())?;
    Ok(place.done_text().to_owned())
}

fn minimize_all_with(
    list: impl FnOnce() -> Result<Vec<Window>, DesktopError>,
    mut minimize: impl FnMut(&Window) -> Result<(), DesktopError>,
) -> Result<String, SystemError> {
    let windows = list()?;
    let mut any_other = false;
    let mut minimized = 0usize;
    let mut failed = 0usize;
    let mut first_error = None;
    for window in &windows {
        if window.is_jarvis() {
            continue;
        }
        any_other = true;
        if matches!(window.place, Place::Minimized) {
            continue;
        }
        match minimize(window) {
            Ok(()) => minimized += 1,
            Err(error) => {
                failed += 1;
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
    }
    if !any_other {
        return Ok("No other window is open.".to_owned());
    }
    if minimized == 0 && failed == 0 {
        return Ok("All other windows are already minimized.".to_owned());
    }
    if minimized == 0
        && let Some(error) = first_error
    {
        return Err(error.into());
    }
    let noun = if minimized == 1 { "window" } else { "windows" };
    if failed > 0 {
        return Ok(format!(
            "{minimized} {noun} minimized; {failed} could not be minimized."
        ));
    }
    Ok(format!("{minimized} {noun} minimized."))
}

fn close_with(
    id: &str,
    list: impl FnOnce() -> Result<Vec<Window>, DesktopError>,
    close: impl FnOnce(&Window) -> Result<CloseOutcome, DesktopError>,
) -> Result<String, SystemError> {
    let windows = list()?;
    let window = find_window(&windows, id)?;
    match close(window)? {
        CloseOutcome::Closed => {
            Ok("The application's window is closed, not Jarvis's own.".to_owned())
        }
        CloseOutcome::StillOpen => Ok(
            "The close request was sent, and the window is still open: the application may be \
             asking whether to save unsaved work."
                .to_owned(),
        ),
        CloseOutcome::Blocked => Err(SystemError::DialogOpen),
    }
}

#[cfg(test)]
mod tests {
    use jarvis_desktop::AppName;

    use super::{
        CloseOutcome, DesktopError, Place, SystemError, Window, WindowPlace, close_with,
        minimize_all_with, place_with,
    };

    const SECRET_TITLE: &str = "SECRET_MAIL_TITLE_987";
    const SECRET_APP: &str = "SECRET_APP_NAME_654";

    fn window(id: usize, program: &str, place: Place) -> Window {
        Window {
            id,
            app: AppName::Program(SECRET_APP.to_owned()),
            described: None,
            program: program.to_owned(),
            title: SECRET_TITLE.to_owned(),
            place,
            pinned: false,
        }
    }

    const ON_SCREEN: Place = Place::OnScreen {
        screen: 1,
        covers: false,
    };

    #[test]
    fn unknown_stale_and_jarvis_ids_are_refused_with_a_relist_hint() {
        let windows = || {
            Ok(vec![
                window(10, "jarvis-shell", ON_SCREEN),
                window(11, "Jarvis-Shell", ON_SCREEN),
                window(20, "winword", ON_SCREEN),
            ])
        };
        for bad in ["", "20", "w", "wabc", "w999", "w10", "w11", SECRET_TITLE] {
            let err = place_with(bad, WindowPlace::Left, windows, |_, _| Ok(())).unwrap_err();
            assert!(matches!(err, SystemError::UnknownWindow), "{bad:?}: {err}");
            let text = err.to_string();
            assert!(text.contains("system.programs"), "{text}");
            assert!(!text.contains(SECRET_TITLE), "{text}");
            assert!(!text.contains(SECRET_APP), "{text}");

            let close_err = close_with(bad, windows, |_| Ok(CloseOutcome::Closed)).unwrap_err();
            assert!(
                matches!(close_err, SystemError::UnknownWindow),
                "{bad:?}: {close_err}"
            );
        }
    }

    #[test]
    fn a_window_under_a_dialog_is_not_said_to_have_been_asked() {
        let list = || Ok(vec![window(20, "winword", ON_SCREEN)]);
        // An error: a success would have a receipt (ADR-0239).
        let blocked = close_with("w20", list, |_| Ok(CloseOutcome::Blocked)).unwrap_err();
        let answer = blocked.to_string();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&answer).expect("fields"),
            serde_json::json!({ "sent": false, "reason": "the window has a dialog of its own open" })
        );
        assert!(!answer.contains(SECRET_TITLE), "{answer}");
    }

    #[test]
    fn a_window_closed_meanwhile_fails_on_place_and_close() {
        // Gone before the action reads the list again.
        let gone =
            place_with("w20", WindowPlace::Right, || Ok(Vec::new()), |_, _| Ok(())).unwrap_err();
        assert!(matches!(gone, SystemError::UnknownWindow));

        // Gone right as the OS call runs.
        let list = || Ok(vec![window(20, "winword", ON_SCREEN)]);
        let race = close_with("w20", list, |_| {
            Err(DesktopError::System {
                what: "the window could not be closed",
                message: "it was closed".to_owned(),
            })
        })
        .unwrap_err();
        assert!(matches!(race, SystemError::Desktop(_)));
    }

    #[test]
    fn minimize_all_spares_jarvis_and_reaches_past_thirty_windows() {
        let mut windows = vec![
            window(1, "jarvis-shell", ON_SCREEN),
            window(2, "Jarvis-Shell", ON_SCREEN),
            window(3, "notepad", Place::Minimized),
        ];
        for id in 10..45 {
            windows.push(window(id, "winword", ON_SCREEN));
        }
        let mut minimized = Vec::new();
        let text = minimize_all_with(
            || Ok(windows),
            |window| {
                minimized.push(window.id);
                Ok(())
            },
        )
        .expect("minimized");
        assert_eq!(minimized, (10..45).collect::<Vec<_>>());
        assert_eq!(text, "35 windows minimized.");
        assert!(!text.contains(SECRET_TITLE));
        assert!(!text.contains(SECRET_APP));
    }

    #[test]
    fn minimize_all_handles_empty_already_minimized_and_refused_windows() {
        let only_jarvis = || Ok(vec![window(1, "jarvis-shell", ON_SCREEN)]);
        assert_eq!(
            minimize_all_with(only_jarvis, |_| Ok(())).expect("ok"),
            "No other window is open."
        );

        let already = || Ok(vec![window(2, "notepad", Place::Minimized)]);
        assert_eq!(
            minimize_all_with(already, |_| panic!("must not be called")).expect("ok"),
            "All other windows are already minimized."
        );

        // One elevated window fails, the other succeeds.
        let mixed = || {
            Ok(vec![
                window(2, "notepad", ON_SCREEN),
                window(3, "admin", ON_SCREEN),
            ])
        };
        let partial = minimize_all_with(mixed, |w| {
            if w.id == 3 {
                Err(DesktopError::System {
                    what: "the window could not be placed",
                    message: "access denied".to_owned(),
                })
            } else {
                Ok(())
            }
        })
        .expect("partial success");
        assert_eq!(partial, "1 window minimized; 1 could not be minimized.");

        // All fail: the OS error is returned.
        let all_fail = minimize_all_with(
            || Ok(vec![window(3, "admin", ON_SCREEN)]),
            |_| {
                Err(DesktopError::System {
                    what: "the window could not be placed",
                    message: "access denied".to_owned(),
                })
            },
        );
        assert!(matches!(all_fail, Err(SystemError::Desktop(_))));
    }

    #[test]
    fn no_action_answer_ever_contains_a_window_title() {
        let list = || Ok(vec![window(20, "browser", ON_SCREEN)]);
        for place in [
            WindowPlace::Minimized,
            WindowPlace::Maximized,
            WindowPlace::Restored,
            WindowPlace::Left,
            WindowPlace::Right,
            WindowPlace::OtherScreen,
        ] {
            let mut seen = None;
            let text = place_with("w20", place, list, |_, arrangement| {
                seen = Some(arrangement);
                Ok(())
            })
            .expect("placed");
            assert_eq!(seen, Some(place.arrangement()));
            assert!(!text.contains(SECRET_TITLE), "{text}");
            assert!(!text.contains(SECRET_APP), "{text}");
            // The model said another window's place was Jarvis's own.
            assert!(text.contains("Jarvis's own did not change"), "{text}");
        }

        let closed = close_with("w20", list, |_| Ok(CloseOutcome::Closed)).expect("closed");
        assert!(!closed.contains(SECRET_TITLE), "{closed}");
        assert!(!closed.contains(SECRET_APP), "{closed}");
        assert!(closed.contains("not Jarvis's own"), "{closed}");

        let still_open =
            close_with("w20", list, |_| Ok(CloseOutcome::StillOpen)).expect("still open is ok");
        assert!(still_open.contains("still open"), "{still_open}");
        assert!(!still_open.contains(SECRET_TITLE), "{still_open}");
        assert!(!still_open.contains(SECRET_APP), "{still_open}");
    }
}
