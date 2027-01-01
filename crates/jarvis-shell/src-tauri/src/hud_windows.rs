//! The HUD's two windows, declared in `tauri.conf.json`: `main`
//! for the full screen, settings, history and first launch, and `orb`, the
//! reduced window. The HUD switches between them itself; the shell places
//! the orb at the bottom right of Jarvis's screen, and the main window as the
//! settings « Affichage » ask (`display`, ADR-0247).
//!
//! The orb is Jarvis's lasting presence (ADR-0247): a request to close its
//! window (Alt+F4, the task bar, the system) is refused and changes nothing.
//! A request to close the main window brings the orb back, as Escape does.
//! Jarvis ends only by « Quitter Jarvis » (the notification area's icon, the
//! orb's menu), `AppHandle::exit`, which asks no window to close; a session
//! that ends or a system that shuts down is never held either, since neither
//! asks a window to close: tao 0.38.0 leaves `WM_QUERYENDSESSION` to Windows
//! and ends the process on `WM_ENDSESSION`. Minimizing is the system's, and
//! shows no orb. Either way the shell tells [`HudPresence`] which windows are
//! on screen.
//!
//! By default the main window fills the screen: `fullscreen: true` in
//! `tauri.conf.json` on Windows and Linux, and the shell's [`try_fill_screen`]
//! at start on macOS, where `tauri.macos.conf.json` leaves it out (the
//! native full screen moves the window to a Space of its own, which hiding
//! it would leave black). Tauri's `set_simple_fullscreen`, macOS's full
//! screen without a Space, is `set_fullscreen` on Windows and Linux.
//!
//! Started by the computer, Jarvis opens the orb alone (`opening`).

use std::sync::Arc;

use jarvis_protocol::{Command, DisplayMode, HudScreen};
use tauri::{AppHandle, Manager, Runtime, Window, WindowEvent};

use crate::HudPresence;
use contract::HudSystem;
use system::SystemHud;

mod contract;
pub(crate) mod display;
mod names;
mod opening;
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

pub(crate) use names::{MAIN_WINDOW, ORB_WINDOW, WayBack};
pub(crate) use opening::Opening;
pub(crate) use reveal::Reveal;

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
    /// whose webview does not learn it (Windows); nothing to do
    /// elsewhere. An error means the page still draws as it did: its
    /// window's state is told again at the next look.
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
        SystemHud::set_visible(self, visible)
    }
}

/// Tells `window`'s page whether it is seen: a page that keeps drawing a
/// hidden window spends the CPU ENF-02 budgets. `false` when the page could
/// not be told (the refusal is logged where it happens), so its window's
/// state is told again at the next look instead of being recorded as done.
fn set_page<W: HudWindow>(label: &str, window: &W, visible: bool) -> bool {
    match window.set_page_visible(visible) {
        Ok(()) => true,
        Err(_refused) => {
            tracing::debug!(window = label, "the page is told again at the next look");
            false
        }
    }
}

/// Shows `main` and focuses it, as the HUD's own switch does (`switch.ts`),
/// from the task bar too. In the mode [`DisplayMode::Fullscreen`], full screen
/// is asked every time: a
/// system may drop it while the window is hidden, and tao 0.38's Linux getter
/// only remembers the last request, so asking it first proves nothing. A
/// refusal is logged and the window still comes back.
///
/// # Errors
///
/// When the window cannot be shown, unminimized or focused.
pub(crate) fn bring_back<W: HudWindow>(main: &W, mode: DisplayMode) -> Result<(), W::Error> {
    main.show()?;
    // Showing a minimized window leaves it in the task bar.
    main.unminimize()?;
    set_page(MAIN_WINDOW, main, true);
    if mode == DisplayMode::Fullscreen {
        try_fill_screen(main);
    }
    main.focus()
}

/// Brings the main window back and hides the orb, which would stay on top of
/// it: what a second launch of Jarvis and a start with no visible window do.
/// `None` for a window that is missing; a refusal is logged, and the orb
/// stays while the main window is not back.
pub(crate) fn restore<W: HudWindow>(main: Option<&W>, orb: Option<&W>, mode: DisplayMode) {
    let Some(main) = main else {
        tracing::warn!("the main window is missing");
        return;
    };
    if let Err(err) = bring_back(main, mode) {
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
/// start with the computer leaves it alone.
pub(crate) fn fill_at_start<R: Runtime>(app: &AppHandle<R>, opening: Opening) {
    if SystemHud::FILLS_AT_START
        && opening == Opening::FullScreen
        && display::mode(app) == DisplayMode::Fullscreen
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

/// Shows the orb, then hides `main`: what a request to close the main window
/// does, as Escape does in the HUD (`switch.ts`). The orb shows first, so the
/// HUD never vanishes in between; a refusal is logged, and `main` stays while
/// the orb is not shown. `None` for a window that is missing.
pub(crate) fn reduce<W: HudWindow>(main: &W, orb: Option<&W>, presence: Option<&HudPresence>) {
    let Some(orb) = orb else {
        tracing::warn!("the orb window is missing");
        return;
    };
    if let Err(err) = orb.show() {
        tracing::warn!(error = %err, "the orb could not be shown");
        return;
    }
    if set_page(ORB_WINDOW, orb, true)
        && let Some(presence) = presence
    {
        presence.set_on_screen(ORB_WINDOW, true);
    }
    hide_main(main, presence);
}

/// Hides `main` and counts it hidden once its page was told: GTK hides it
/// after this returns, so asking the window now would still say shown.
fn hide_main<W: HudWindow>(main: &W, presence: Option<&HudPresence>) {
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
/// Answers what it became, when it changed.
pub(crate) fn look<W: HudWindow>(label: &str, window: &W, presence: &HudPresence) -> Option<Look> {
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
                return Some(if on_screen { Look::Came } else { Look::Left });
            }
        }
        Err(err) => tracing::debug!(error = %err, window = label, "a window's state is unknown"),
    }
    None
}

/// What [`look`] saw happen to a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// It came on screen.
    Came,
    /// It left the screen.
    Left,
}

/// Looks at both windows: one's event may be the only sign of what happened
/// to the other, since no event says a window was shown or hidden. One that
/// comes on screen may find other settings or other screens than it left, and
/// the orb may have to go back to its corner.
pub(crate) fn refresh<R: Runtime>(app: &AppHandle<R>) {
    // Managed in `setup`, before any page can report or be closed.
    let Some(presence) = app.try_state::<Arc<HudPresence>>() else {
        return;
    };
    let mut came = false;
    for label in [MAIN_WINDOW, ORB_WINDOW] {
        if let Some(window) = app.get_webview_window(label) {
            let seen = look(label, &window, &presence);
            came |= seen == Some(Look::Came);
            if seen.is_some() && label == ORB_WINDOW {
                display::keep_orb_in_its_corner(app);
            }
        }
    }
    if came {
        display::settle(app);
    }
}

/// What the shell does for a window event.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WindowAction {
    /// Nothing.
    None,
    /// End Jarvis: the main window is gone.
    Exit,
    /// Keep the orb's window as it is: the orb is Jarvis's lasting presence.
    Stay,
    /// Keep the main window, show the orb and hide the main window, as
    /// Escape does.
    Reduce,
}

impl WindowAction {
    /// Whether the window asked to close stays: Tauri is told to
    /// `prevent_close`.
    pub(crate) fn keeps_the_window(&self) -> bool {
        matches!(self, Self::Stay | Self::Reduce)
    }
}

/// How a window is going away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Closing {
    /// Someone asks to close it (Alt+F4, the task bar, the system).
    Requested,
    /// It is gone.
    Destroyed,
}

/// What `closing` the window `label` asks of the shell.
pub(crate) fn action(label: &str, closing: Closing) -> WindowAction {
    match (label, closing) {
        (MAIN_WINDOW, Closing::Requested) => WindowAction::Reduce,
        (MAIN_WINDOW, Closing::Destroyed) => WindowAction::Exit,
        (ORB_WINDOW, Closing::Requested) => WindowAction::Stay,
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
        WindowEvent::Resized(size) => {
            if window.label() == ORB_WINDOW {
                display::orb_resized(app, *size);
            }
            refresh(app);
            if window.label() == MAIN_WINDOW {
                display::main_moved(app);
            }
            return;
        }
        WindowEvent::Focused(_) => return refresh(app),
        // No event says a screen is unplugged, but the system then moves the
        // windows it held. The user cannot move the orb.
        WindowEvent::Moved(_) if window.label() == ORB_WINDOW => return display::settle(app),
        WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. }
            if window.label() == MAIN_WINDOW =>
        {
            return display::main_moved(app);
        }
        _ => return,
    };
    let action = action(window.label(), closing);
    if let WindowEvent::CloseRequested { api, .. } = event
        && action.keeps_the_window()
    {
        api.prevent_close();
    }
    match action {
        WindowAction::None | WindowAction::Stay => {}
        WindowAction::Exit => app.exit(0),
        WindowAction::Reduce => {
            let presence = app.try_state::<Arc<HudPresence>>();
            if let Some(main) = app.get_webview_window(MAIN_WINDOW) {
                reduce(
                    &main,
                    app.get_webview_window(ORB_WINDOW).as_ref(),
                    presence.as_ref().map(|state| state.as_ref()),
                );
                display::settle(app);
            }
        }
    }
}

/// Whether the window `label` may send `command`: the orb reports its
/// visibility, closes a notice shown by it, answers the approval
/// card shown by it and sends its menu's items: the
/// full screen and the settings through `hud.show` (those two, with no page),
/// listening through `listen.pause` and `listen.wake`, and the voice through
/// `speech.stop` and `voice.output`. The main window sends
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
                | Command::VoiceOutput { .. }
        )
}

#[cfg(test)]
mod tests;
