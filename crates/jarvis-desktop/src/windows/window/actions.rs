//! Windows: placing, minimizing, maximizing, restoring, moving across screens
//! and asking a window to close (ADR-0149).

use std::time::{Duration, Instant};

use winsafe::{HWND, HwndPlace, POINT, SIZE, SysResult, co, msg};

use super::handles::{FRONT_POLL, FRONT_WAIT, area_of, handle_of, is_listed};
use crate::area::{Area, next_screen};
use crate::error::DesktopError;
use crate::window::{Arrangement, CloseOutcome, Window};

/// How long to wait for a window to leave the taskbar after `WM_CLOSE`,
/// proposed: same wait as a capture's first frame (ADR-0147, ADR-0149).
const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// Which half of its screen's working area a window snaps to.
#[derive(Debug, Clone, Copy)]
enum Half {
    Left,
    Right,
}

/// Puts `window` into `arrangement`.
pub(super) fn place(window: &Window, arrangement: Arrangement) -> Result<(), DesktopError> {
    let what = "the window could not be placed";
    let handle = handle_of(window.id).ok_or_else(|| DesktopError::System {
        what,
        message: "it was closed".to_owned(),
    })?;
    match arrangement {
        Arrangement::Minimized => handle
            .ShowWindowAsync(co::SW::MINIMIZE)
            .map_err(DesktopError::system(what)),
        Arrangement::Maximized => handle
            .ShowWindowAsync(co::SW::SHOWMAXIMIZED)
            .map_err(DesktopError::system(what)),
        Arrangement::Restored => handle
            .ShowWindowAsync(co::SW::RESTORE)
            .map_err(DesktopError::system(what)),
        Arrangement::Left => snap(&handle, Half::Left, what),
        Arrangement::Right => snap(&handle, Half::Right, what),
        Arrangement::OtherScreen => move_to_other_screen(&handle, what),
    }
}

/// Asks `window` to close with `WM_CLOSE`, without killing its application,
/// and waits up to [`CLOSE_WAIT`] to see whether it leaves the taskbar.
pub(super) fn close(window: &Window) -> Result<CloseOutcome, DesktopError> {
    let what = "the window could not be closed";
    let handle = handle_of(window.id).ok_or_else(|| DesktopError::System {
        what,
        message: "it was closed".to_owned(),
    })?;
    request_close(
        handle.IsWindowEnabled(),
        || post_close(&handle).map_err(DesktopError::system(what)),
        || is_listed(window.id),
    )
}

/// Posts the request and waits for the window to leave the taskbar. A disabled
/// window has a dialog of its own open: its close button does nothing then, and
/// a `WM_CLOSE` posted anyway may destroy it under that dialog, so none is.
fn request_close(
    enabled: bool,
    post: impl FnOnce() -> Result<(), DesktopError>,
    mut listed: impl FnMut() -> bool,
) -> Result<CloseOutcome, DesktopError> {
    if !enabled {
        return Ok(CloseOutcome::Blocked);
    }
    post()?;
    let deadline = Instant::now() + CLOSE_WAIT;
    while listed() {
        if Instant::now() >= deadline {
            return Ok(CloseOutcome::StillOpen);
        }
        std::thread::sleep(FRONT_POLL);
    }
    Ok(CloseOutcome::Closed)
}

/// Moves `handle` to the left or right half of its screen's working area.
fn snap(handle: &HWND, half: Half, what: &'static str) -> Result<(), DesktopError> {
    let _was_maximized: bool = restore_for_move(handle, what)?;
    let monitor = handle.MonitorFromWindow(co::MONITOR::DEFAULTTONEAREST);
    let info = monitor
        .GetMonitorInfo()
        .map_err(DesktopError::system(what))?;
    let work = area_of(info.rcWork);
    let target = match half {
        Half::Left => work.left_half(),
        Half::Right => work.right_half(),
    };
    move_to(handle, target, what)
}

/// Moves `handle` to the next screen in `EnumDisplayMonitors`'s order,
/// keeping its relative place and maximized state.
fn move_to_other_screen(handle: &HWND, what: &'static str) -> Result<(), DesktopError> {
    let screens = monitors(what)?;
    if screens.len() < 2 {
        return Err(DesktopError::System {
            what,
            message: "only one screen is connected".to_owned(),
        });
    }
    let was_maximized = restore_for_move(handle, what)?;
    let current = handle.MonitorFromWindow(co::MONITOR::DEFAULTTONEAREST);
    let info = current
        .GetMonitorInfo()
        .map_err(DesktopError::system(what))?;
    let from = area_of(info.rcWork);
    let to = next_screen(&screens, current.ptr().addr()).ok_or_else(|| DesktopError::System {
        what,
        message: "only one screen is connected".to_owned(),
    })?;
    let rect = area_of(handle.GetWindowRect().map_err(DesktopError::system(what))?);
    move_to(handle, rect.moved_to(from, to), what)?;
    if was_maximized {
        handle
            .ShowWindowAsync(co::SW::SHOWMAXIMIZED)
            .map_err(DesktopError::system(what))?;
    }
    Ok(())
}

/// Restores `handle` until it is neither minimized nor maximized, bounded by
/// `FRONT_WAIT`, and reports whether it was maximized. `ShowWindowAsync` does
/// not wait, and a window minimized while maximized restores as maximized, so
/// it may need a second restore.
fn restore_for_move(handle: &HWND, what: &'static str) -> Result<bool, DesktopError> {
    let deadline = Instant::now() + FRONT_WAIT;
    if handle.IsIconic() {
        handle
            .ShowWindowAsync(co::SW::RESTORE)
            .map_err(DesktopError::system(what))?;
        while handle.IsIconic() {
            if Instant::now() >= deadline {
                return Err(DesktopError::System {
                    what,
                    message: "the window did not restore in time".to_owned(),
                });
            }
            std::thread::sleep(FRONT_POLL);
        }
    }
    let was_maximized = handle.IsZoomed();
    if was_maximized {
        handle
            .ShowWindowAsync(co::SW::RESTORE)
            .map_err(DesktopError::system(what))?;
        while handle.IsZoomed() {
            if Instant::now() >= deadline {
                return Err(DesktopError::System {
                    what,
                    message: "the window did not restore in time".to_owned(),
                });
            }
            std::thread::sleep(FRONT_POLL);
        }
    }
    Ok(was_maximized)
}

/// Sets `handle`'s bounds asynchronously without changing Z-order or focus.
fn move_to(handle: &HWND, target: Area, what: &'static str) -> Result<(), DesktopError> {
    handle
        .SetWindowPos(
            HwndPlace::None,
            POINT {
                x: target.left,
                y: target.top,
            },
            SIZE {
                cx: target.width(),
                cy: target.height(),
            },
            co::SWP::ASYNCWINDOWPOS | co::SWP::NOZORDER | co::SWP::NOACTIVATE,
        )
        .map_err(DesktopError::system(what))
}

/// The screens and their working areas, in `EnumDisplayMonitors`'s order.
fn monitors(what: &'static str) -> Result<Vec<(usize, Area)>, DesktopError> {
    let dc = HWND::DESKTOP.GetDC().map_err(DesktopError::system(what))?;
    let mut screens = Vec::new();
    dc.EnumDisplayMonitors(None, |monitor, _dc, _rect| {
        if let Ok(info) = monitor.GetMonitorInfo() {
            screens.push((monitor.ptr().addr(), area_of(info.rcWork)));
        }
        true
    })
    .map_err(DesktopError::system(what))?;
    Ok(screens)
}

/// Posts `WM_CLOSE` to `handle`, without waiting for the window's thread.
#[expect(
    unsafe_code,
    reason = "winsafe marks HWND::PostMessage unsafe, and no maintained safe crate posts WM_CLOSE without another Windows binding (ADR-0149)"
)]
fn post_close(handle: &HWND) -> SysResult<()> {
    // SAFETY: `msg::WmClose {}` carries no pointer (`wParam = 0`,
    // `lParam = 0`), and `handle` was just read from `EnumWindows`.
    unsafe { handle.PostMessage(msg::WmClose {}) }
}

#[cfg(test)]
mod tests {
    use super::{Arrangement, CloseOutcome, Window, close, place, request_close};
    use crate::window::{AppName, Place};

    #[test]
    fn a_window_under_its_own_dialog_is_not_asked_to_close() {
        let mut posted = 0;
        let mut ask = |enabled| {
            request_close(
                enabled,
                || {
                    posted += 1;
                    Ok(())
                },
                || false,
            )
        };
        assert!(matches!(ask(false), Ok(CloseOutcome::Blocked)));
        assert!(matches!(ask(true), Ok(CloseOutcome::Closed)));
        assert_eq!(posted, 1);
    }

    #[test]
    fn a_closed_window_is_never_placed_or_closed() {
        let closed = Window {
            id: usize::MAX,
            app: AppName::Program("Notes".to_owned()),
            described: None,
            program: "notes".to_owned(),
            title: "Notes".to_owned(),
            place: Place::Minimized,
            pinned: false,
        };
        assert!(place(&closed, Arrangement::Left).is_err());
        assert!(place(&closed, Arrangement::Minimized).is_err());
        assert!(close(&closed).is_err());
    }
}
