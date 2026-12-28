//! Windows: window handles, taskbar visibility and rectangle conversion shared
//! by listing, raising, placing and closing.

use std::time::Duration;

use winsafe::{DwmAttr, EnumWindows, HWND, RECT, SysResult, co};

use crate::area::Area;

/// How long a window may take to come to the front or restore: what the
/// writing plugin gives its own.
pub(super) const FRONT_WAIT: Duration = Duration::from_millis(500);

/// How often a window's state is looked at meanwhile.
pub(super) const FRONT_POLL: Duration = Duration::from_millis(10);

/// The system's handle of the window numbered `id`, found among the windows
/// open now: no number is trusted as a handle.
pub(super) fn handle_of(id: usize) -> Option<HWND> {
    let mut found = None;
    // Stopping at the window found is reported as an error.
    let _stopped: SysResult<()> = EnumWindows(|handle: HWND| {
        let other = handle.ptr().addr() != id;
        if !other {
            found = Some(handle);
        }
        other
    });
    found
}

/// Converts a Win32 rectangle into an [`Area`].
pub(super) const fn area_of(rect: RECT) -> Area {
    Area {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

/// Whether the window numbered `id` is still open and shown in the taskbar.
pub(super) fn is_listed(id: usize) -> bool {
    handle_of(id).is_some_and(|handle| Looks::of(&handle).in_taskbar())
}

/// What decides whether the taskbar shows a window.
#[derive(Debug, Clone, Copy)]
pub(super) struct Looks {
    visible: bool,
    /// Made invisible by the system: a Store application at rest, another
    /// virtual desktop.
    cloaked: bool,
    /// Another window's dialog.
    owned: bool,
    style: co::WS_EX,
}

impl Looks {
    pub(super) fn of(handle: &HWND) -> Self {
        Self {
            visible: handle.IsWindowVisible(),
            cloaked: matches!(
                handle.DwmGetWindowAttribute(co::DWMWA::CLOAKED),
                Ok(DwmAttr::Cloaked(by)) if by.raw() != 0
            ),
            owned: handle.GetWindow(co::GW::OWNER).is_ok(),
            style: handle.style_ex(),
        }
    }

    /// Whether the taskbar shows it, by its documented rule.
    pub(super) fn in_taskbar(self) -> bool {
        let apart = self.owned
            || self.style.has(co::WS_EX::TOOLWINDOW)
            || self.style.has(co::WS_EX::NOACTIVATE);
        self.visible && !self.cloaked && (!apart || self.style.has(co::WS_EX::APPWINDOW))
    }
}

#[cfg(test)]
mod tests {
    use super::{Looks, co};

    #[test]
    fn the_taskbar_shows_no_hidden_window_nor_another_s_dialog() {
        let plain = Looks {
            visible: true,
            cloaked: false,
            owned: false,
            style: co::WS_EX::default(),
        };
        let with = |style| Looks { style, ..plain };
        assert!(plain.in_taskbar());
        let hidden = [
            Looks {
                visible: false,
                ..plain
            },
            Looks {
                cloaked: true,
                ..plain
            },
            Looks {
                owned: true,
                ..plain
            },
            with(co::WS_EX::TOOLWINDOW),
            with(co::WS_EX::NOACTIVATE),
        ];
        assert!(!hidden.into_iter().any(Looks::in_taskbar));
        // A window that asks for its button has it.
        assert!(with(co::WS_EX::APPWINDOW | co::WS_EX::TOOLWINDOW).in_taskbar());
    }
}
