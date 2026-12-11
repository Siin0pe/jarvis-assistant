//! The HUD's two windows (JAR-136), declared in `tauri.conf.json`: `main`
//! for the full screen, settings, history and first launch, and `orb`, the
//! reduced window. The HUD switches between them itself; the shell places
//! the orb at the bottom right of the primary screen, and turns a close of
//! the orb (Alt+F4 once focused) into a way back to the main window, full
//! screen (JAR-181).
//!
//! Closing the main window hides it (JAR-187, ADR-0049): Jarvis goes on
//! listening, and its icon in the notification area brings it back. Without
//! that icon, closing it ends Jarvis, which would otherwise run with no way
//! back. Minimizing is the system's, and shows no orb. Either way the shell
//! tells [`HudPresence`] which windows are on screen.
//!
//! The main window fills the screen: `fullscreen: true` in
//! `tauri.conf.json` on Windows and Linux, and the shell's [`try_fill_screen`]
//! at start on macOS, where `tauri.macos.conf.json` leaves it out (the
//! native full screen moves the window to a Space of its own, which hiding
//! it would leave black). Tauri's `set_simple_fullscreen`, macOS's full
//! screen without a Space, is `set_fullscreen` on Windows and Linux.
//!
//! Started by the computer, Jarvis opens no window (JAR-189, `hidden`).

use std::sync::Arc;

use jarvis_protocol::{Command, HudScreen};
use tauri::{AppHandle, Manager, Runtime, Window, WindowEvent};

use crate::HudPresence;
use crate::tray::Tray;

mod hidden;
mod names;
mod placement;
mod reveal;
#[cfg(target_os = "linux")]
#[path = "hud_windows/system/linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "hud_windows/system/macos.rs"]
mod system;
#[cfg(windows)]
#[path = "hud_windows/system/windows.rs"]
mod system;

pub(crate) use hidden::{at_start, open_hidden};
pub(crate) use names::{MAIN_WINDOW, ORB_WINDOW, WayBack};
pub(crate) use reveal::Reveal;

/// Moves the orb's window to its place ([`placement::place`]).
pub(crate) fn place_orb<R: Runtime>(app: &AppHandle<R>) {
    if let Some(orb) = app.get_webview_window(ORB_WINDOW) {
        placement::place(&orb);
    } else {
        tracing::warn!("the orb window is missing");
    }
}

/// What the shell needs of a window: Tauri's in the app, a fake in tests.
pub(crate) trait HudWindow {
    /// The window's error.
    type Error: std::fmt::Display;
    /// Shows the window.
    fn show(&self) -> Result<(), Self::Error>;
    /// Hides it, out of the task bar too.
    fn hide(&self) -> Result<(), Self::Error>;
    /// Takes it back from the task bar; nothing when it is not minimized.
    fn unminimize(&self) -> Result<(), Self::Error>;
    /// Makes it fill the screen; nothing when it already does.
    fn fill_screen(&self) -> Result<(), Self::Error>;
    /// Gives it the keyboard focus.
    fn focus(&self) -> Result<(), Self::Error>;
    /// Whether it is shown, minimized or not.
    fn is_shown(&self) -> Result<bool, Self::Error>;
    /// Whether it is minimized.
    fn is_minimized(&self) -> Result<bool, Self::Error>;
    /// Tells the window's page whether the window is seen, for a system
    /// whose webview does not learn it (Windows, JAR-196); nothing to do
    /// elsewhere. An error means the page still draws as it did: its
    /// window's state is told again at the next look (JAR-243).
    fn set_page_visible(&self, visible: bool) -> Result<(), String>;
}

impl<R: Runtime> HudWindow for tauri::WebviewWindow<R> {
    type Error = tauri::Error;
    fn show(&self) -> tauri::Result<()> {
        tauri::WebviewWindow::show(self)
    }
    fn hide(&self) -> tauri::Result<()> {
        tauri::WebviewWindow::hide(self)
    }
    fn unminimize(&self) -> tauri::Result<()> {
        tauri::WebviewWindow::unminimize(self)
    }
    fn fill_screen(&self) -> tauri::Result<()> {
        self.set_simple_fullscreen(true)
    }
    fn focus(&self) -> tauri::Result<()> {
        self.set_focus()
    }
    fn is_shown(&self) -> tauri::Result<bool> {
        self.is_visible()
    }
    fn is_minimized(&self) -> tauri::Result<bool> {
        tauri::WebviewWindow::is_minimized(self)
    }
    fn set_page_visible(&self, visible: bool) -> Result<(), String> {
        system::set_visible(self, visible)
    }
}

/// Tells `window`'s page whether it is seen: a page that keeps drawing a
/// hidden window spends the CPU ENF-02 budgets. `false` when the page could
/// not be told (the refusal is logged where it happens), so its window's
/// state is told again at the next look instead of being recorded as done
/// (JAR-243).
fn set_page<W: HudWindow>(label: &str, window: &W, visible: bool) -> bool {
    match window.set_page_visible(visible) {
        Ok(()) => true,
        Err(_refused) => {
            tracing::debug!(window = label, "the page is told again at the next look");
            false
        }
    }
}

/// Shows `main` full screen and focuses it, as the HUD's own switch does
/// (`switch.ts`), from the task bar too. Full screen is asked every time: a
/// system may drop it while the window is hidden, and tao 0.38's Linux getter
/// only remembers the last request, so asking it first proves nothing. A
/// refusal is logged and the window still comes back.
///
/// # Errors
///
/// When the window cannot be shown, unminimized or focused.
pub(crate) fn bring_back<W: HudWindow>(main: &W) -> Result<(), W::Error> {
    main.show()?;
    // Showing a minimized window leaves it in the task bar.
    main.unminimize()?;
    set_page(MAIN_WINDOW, main, true);
    try_fill_screen(main);
    main.focus()
}

/// Brings the main window back and hides the orb, which would stay on top of
/// it: what closing the orb does, a second launch of Jarvis (JAR-196) and a
/// start with no visible window. `None` for a window that is missing; a
/// refusal is logged, and the orb stays while the main window is not back.
pub(crate) fn restore<W: HudWindow>(main: Option<&W>, orb: Option<&W>) {
    let Some(main) = main else {
        tracing::warn!("the main window is missing");
        return;
    };
    if let Err(err) = bring_back(main) {
        tracing::warn!(error = %err, "the main window could not be shown or focused");
        return;
    }
    if let Some(orb) = orb {
        if let Err(err) = orb.hide() {
            tracing::warn!(error = %err, "the orb could not be hidden");
            return;
        }
        set_page(ORB_WINDOW, orb, false);
    }
}

/// Makes the main window fill the screen at start where the shell does it
/// (macOS, `set_simple_fullscreen`); `tauri.conf.json` does elsewhere. A
/// start with no window leaves it alone.
pub(crate) fn fill_at_start<R: Runtime>(app: &AppHandle<R>, hidden: bool) {
    if system::FILLS_AT_START
        && !hidden
        && let Some(main) = app.get_webview_window(MAIN_WINDOW)
    {
        try_fill_screen(&main);
    }
}

/// Makes `main` fill the screen, logging a refusal.
pub(crate) fn try_fill_screen<W: HudWindow>(main: &W) {
    if let Err(err) = main.fill_screen() {
        tracing::warn!(error = %err, "the main window could not fill the screen");
    }
}

/// Hides `main`, closed by the user, and counts it hidden once its page was
/// told: GTK hides it after this returns, so asking the window now would
/// still say shown.
pub(crate) fn hide_to_tray<W: HudWindow>(main: &W, presence: Option<&HudPresence>) {
    if let Err(err) = main.hide() {
        tracing::warn!(error = %err, "the main window could not be hidden");
        return;
    }
    if set_page(MAIN_WINDOW, main, false)
        && let Some(presence) = presence
    {
        presence.set_on_screen(MAIN_WINDOW, false);
    }
}

/// Tells `presence` whether `window`, labelled `label`, is on screen: shown
/// and not minimized. A window that cannot say keeps what was known of it.
pub(crate) fn look<W: HudWindow>(label: &str, window: &W, presence: &HudPresence) {
    let on_screen = match window.is_shown() {
        Ok(shown) => window.is_minimized().map(|minimized| shown && !minimized),
        Err(err) => Err(err),
    };
    match on_screen {
        Ok(on_screen) => {
            // A page draws by default: tell it only when its window's state
            // changes, never at each resize, and record the state only once
            // it was told: a refused tell is asked again at the next look.
            if presence.on_screen(label) != on_screen && set_page(label, window, on_screen) {
                presence.set_on_screen(label, on_screen);
            }
        }
        Err(err) => tracing::debug!(error = %err, window = label, "a window's state is unknown"),
    }
}

/// Looks at both windows: one's event may be the only sign of what happened
/// to the other, since no event says a window was shown or hidden.
pub(crate) fn refresh<R: Runtime>(app: &AppHandle<R>) {
    // Managed in `setup`, before any page can report or be closed.
    let Some(presence) = app.try_state::<Arc<HudPresence>>() else {
        return;
    };
    for label in [MAIN_WINDOW, ORB_WINDOW] {
        if let Some(window) = app.get_webview_window(label) {
            look(label, &window, &presence);
        }
    }
}

/// What the shell does for a window event.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WindowAction {
    /// Nothing.
    None,
    /// End Jarvis: the main window is gone.
    Exit,
    /// Keep the main window and hide it: the notification area brings it
    /// back.
    Hide,
    /// Keep the orb's window, show the main one and hide the orb: closing
    /// the orb would leave Jarvis running with no window.
    Restore,
}

/// How a window is going away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Closing {
    /// The user asks to close it (a close button, Alt+F4).
    Requested,
    /// It is gone.
    Destroyed,
}

/// What `closing` the window `label` asks of the shell.
pub(crate) fn action(label: &str, closing: Closing, way_back: WayBack) -> WindowAction {
    match (label, closing, way_back) {
        (MAIN_WINDOW, Closing::Requested, WayBack::Tray) => WindowAction::Hide,
        (MAIN_WINDOW, Closing::Destroyed, _) => WindowAction::Exit,
        (ORB_WINDOW, Closing::Requested, _) => WindowAction::Restore,
        _ => WindowAction::None,
    }
}

/// Applies [`action`] to an event of `window`, and looks at the windows
/// again after one that comes with a minimize, a restore, a show or a hide.
pub(crate) fn on_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    let app = window.app_handle();
    let closing = match event {
        WindowEvent::CloseRequested { .. } => Closing::Requested,
        WindowEvent::Destroyed => Closing::Destroyed,
        // Windows reports a minimize as a size of zero, and moves the focus.
        WindowEvent::Resized(_) | WindowEvent::Focused(_) => return refresh(app),
        _ => return,
    };
    let way_back = if app.try_state::<Tray<R>>().is_some() {
        WayBack::Tray
    } else {
        WayBack::None
    };
    let action = action(window.label(), closing, way_back);
    if let WindowEvent::CloseRequested { api, .. } = event
        && matches!(action, WindowAction::Hide | WindowAction::Restore)
    {
        api.prevent_close();
    }
    match action {
        WindowAction::None => {}
        WindowAction::Exit => app.exit(0),
        WindowAction::Hide => {
            let presence = app.try_state::<Arc<HudPresence>>();
            if let Some(main) = app.get_webview_window(MAIN_WINDOW) {
                hide_to_tray(&main, presence.as_ref().map(|state| state.as_ref()));
            }
        }
        WindowAction::Restore => restore(
            app.get_webview_window(MAIN_WINDOW).as_ref(),
            app.get_webview_window(ORB_WINDOW).as_ref(),
        ),
    }
}

/// Whether the window `label` may send `command`: the orb reports its
/// visibility, closes a notice shown by it (JAR-148), answers the approval
/// card shown by it (JAR-147) and sends its menu's items (JAR-188): the
/// full screen and the settings through `hud.show` (those two, with no page),
/// listening through `listen.pause` and `listen.wake`, and the voice through
/// `speech.stop`. The main window sends
/// any command. A notice's buttons run a plugin's tool (`tool.run`): they
/// stay in the main window, as does anything that starts a turn.
pub(crate) fn may_send(label: &str, command: &Command) -> bool {
    label != ORB_WINDOW
        || matches!(
            command,
            Command::HudVisibility { .. }
                | Command::NoticeDismiss { .. }
                | Command::PermissionDecide { .. }
                | Command::HudShow {
                    screen: HudScreen::Fullscreen | HudScreen::Settings,
                    page: None,
                }
                | Command::ListenPause
                | Command::ListenWake
                | Command::SpeechStop
        )
}

#[cfg(test)]
mod tests;
