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
mod placement;

pub(crate) use hidden::{must_show, open_hidden};

/// The main window's label.
pub(crate) const MAIN_WINDOW: &str = "main";
/// The reduced window's label.
pub(crate) const ORB_WINDOW: &str = "orb";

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
    try_fill_screen(main);
    main.focus()
}

/// Makes `main` fill the screen, logging a refusal.
pub(crate) fn try_fill_screen<W: HudWindow>(main: &W) {
    if let Err(err) = main.fill_screen() {
        tracing::warn!(error = %err, "the main window could not fill the screen");
    }
}

/// Hides `main`, closed by the user, and counts it hidden at once: GTK hides
/// it after this returns, so asking the window now would still say shown.
pub(crate) fn hide_to_tray<W: HudWindow>(main: &W, presence: Option<&HudPresence>) {
    if let Err(err) = main.hide() {
        tracing::warn!(error = %err, "the main window could not be hidden");
        return;
    }
    if let Some(presence) = presence {
        presence.set_on_screen(MAIN_WINDOW, false);
    }
}

/// Tells `presence` whether `window`, labelled `label`, is on screen: shown
/// and not minimized. A window that cannot say keeps what was known of it.
pub(crate) fn look<W: HudWindow>(label: &str, window: &W, presence: &HudPresence) {
    let on_screen = window
        .is_shown()
        .and_then(|shown| Ok(shown && !window.is_minimized()?));
    match on_screen {
        Ok(on_screen) => presence.set_on_screen(label, on_screen),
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

/// How a hidden Jarvis is brought back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WayBack {
    /// By its icon in the notification area.
    Tray,
    /// By nothing: the icon could not be installed.
    None,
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
        WindowAction::Restore => {
            let shown = app
                .get_webview_window(MAIN_WINDOW)
                .map(|main| bring_back(&main));
            match shown {
                Some(Ok(())) => {
                    if let Err(err) = window.hide() {
                        tracing::warn!(error = %err, "the orb could not be hidden");
                    }
                }
                Some(Err(err)) => {
                    tracing::warn!(error = %err, "the main window could not be shown or focused");
                }
                None => tracing::warn!("the main window is missing"),
            }
        }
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
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    /// A window that keeps its state and logs what is done to it, refusing
    /// full screen when `refuses` says so.
    #[derive(Default)]
    struct FakeWindow {
        log: RefCell<Vec<&'static str>>,
        shown: Cell<bool>,
        minimized: Cell<bool>,
        refuses: bool,
    }

    impl FakeWindow {
        fn shown() -> Self {
            Self {
                shown: Cell::new(true),
                ..Self::default()
            }
        }

        fn done(&self, what: &'static str) {
            self.log.borrow_mut().push(what);
        }
    }

    impl HudWindow for FakeWindow {
        type Error = &'static str;
        fn show(&self) -> Result<(), &'static str> {
            self.shown.set(true);
            self.done("show");
            Ok(())
        }
        fn hide(&self) -> Result<(), &'static str> {
            self.shown.set(false);
            self.done("hide");
            Ok(())
        }
        fn unminimize(&self) -> Result<(), &'static str> {
            self.minimized.set(false);
            self.done("unminimize");
            Ok(())
        }
        fn fill_screen(&self) -> Result<(), &'static str> {
            self.done("fill");
            if self.refuses { Err("refused") } else { Ok(()) }
        }
        fn focus(&self) -> Result<(), &'static str> {
            self.done("focus");
            Ok(())
        }
        fn is_shown(&self) -> Result<bool, &'static str> {
            Ok(self.shown.get())
        }
        fn is_minimized(&self) -> Result<bool, &'static str> {
            Ok(self.minimized.get())
        }
    }

    /// The HUD at start: the main window shown, the orb hidden, and both
    /// pages saying they are visible, as a webview that is not told its
    /// window is hidden does.
    fn hud() -> (FakeWindow, FakeWindow, HudPresence) {
        let (main, orb) = (FakeWindow::shown(), FakeWindow::default());
        let presence = HudPresence::new();
        presence.set(MAIN_WINDOW, true);
        presence.set(ORB_WINDOW, true);
        look_both(&main, &orb, &presence);
        (main, orb, presence)
    }

    fn look_both(main: &FakeWindow, orb: &FakeWindow, presence: &HudPresence) {
        look(MAIN_WINDOW, main, presence);
        look(ORB_WINDOW, orb, presence);
    }

    #[test]
    fn a_closed_main_window_is_hidden_shows_no_orb_and_counts_as_hidden() {
        let (main, orb, presence) = hud();
        assert!(presence.is_visible());
        hide_to_tray(&main, Some(&presence));
        assert_eq!(*main.log.borrow(), ["hide"]);
        assert!(!orb.shown.get());
        assert!(!presence.is_visible());
    }

    #[test]
    fn a_minimized_main_window_stays_minimized_shows_no_orb_and_counts_as_hidden() {
        let (main, orb, presence) = hud();
        main.minimized.set(true);
        look_both(&main, &orb, &presence);
        assert!(main.log.borrow().is_empty() && orb.log.borrow().is_empty());
        assert!(!presence.is_visible());
        // Clicked in the task bar: seen again.
        main.minimized.set(false);
        look_both(&main, &orb, &presence);
        assert!(presence.is_visible());
    }

    #[test]
    fn the_orb_mode_keeps_the_hud_seen() {
        let (main, orb, presence) = hud();
        // « Réduire » or Escape (`switch.ts`): the orb, then the main hidden.
        orb.shown.set(true);
        main.shown.set(false);
        look_both(&main, &orb, &presence);
        assert!(presence.is_visible());
        orb.shown.set(false);
        look_both(&main, &orb, &presence);
        assert!(!presence.is_visible());
    }

    #[test]
    fn the_main_window_comes_back_from_the_task_bar_full_screen_and_focused() {
        let main = FakeWindow::default();
        main.minimized.set(true);
        assert_eq!(bring_back(&main), Ok(()));
        assert_eq!(*main.log.borrow(), ["show", "unminimize", "fill", "focus"]);
        assert!(main.shown.get() && !main.minimized.get());
    }

    #[test]
    fn a_refused_full_screen_still_brings_the_main_window_back() {
        let main = FakeWindow {
            refuses: true,
            ..FakeWindow::default()
        };
        assert_eq!(bring_back(&main), Ok(()));
        assert_eq!(*main.log.borrow(), ["show", "unminimize", "fill", "focus"]);
    }

    #[test]
    fn closing_the_main_window_hides_it_while_the_notification_area_brings_it_back() {
        let close = |way_back| action(MAIN_WINDOW, Closing::Requested, way_back);
        assert_eq!(close(WayBack::Tray), WindowAction::Hide);
        // No icon: the window closes, and its end ends Jarvis.
        assert_eq!(close(WayBack::None), WindowAction::None);
    }

    #[test]
    fn only_the_main_window_gone_ends_jarvis() {
        for way_back in [WayBack::Tray, WayBack::None] {
            let gone = |label| action(label, Closing::Destroyed, way_back);
            assert_eq!(gone(MAIN_WINDOW), WindowAction::Exit);
            assert_eq!(gone(ORB_WINDOW), WindowAction::None);
        }
    }

    #[test]
    fn closing_the_orb_brings_the_main_window_back() {
        for way_back in [WayBack::Tray, WayBack::None] {
            assert_eq!(
                action(ORB_WINDOW, Closing::Requested, way_back),
                WindowAction::Restore
            );
        }
    }

    #[test]
    fn the_orb_reports_its_visibility_closes_notices_answers_cards_and_sends_its_menu() {
        let visibility = Command::HudVisibility { visible: true };
        assert!(may_send(ORB_WINDOW, &visibility));
        let dismiss = Command::NoticeDismiss {
            id: jarvis_protocol::NoticeId::new("notice-1"),
        };
        assert!(may_send(ORB_WINDOW, &dismiss));
        let decide = Command::PermissionDecide {
            plan_id: jarvis_protocol::PlanId::new("plan-1"),
            decision: jarvis_protocol::UserDecision::AllowOnce,
            rejected: Vec::new(),
        };
        assert!(may_send(ORB_WINDOW, &decide));
        // The orb's menu (JAR-188): its screens, its listening items, the voice.
        for command in [
            Command::HudShow {
                screen: jarvis_protocol::HudScreen::Fullscreen,
                page: None,
            },
            Command::HudShow {
                screen: jarvis_protocol::HudScreen::Settings,
                page: None,
            },
            Command::ListenPause,
            Command::ListenWake,
            Command::SpeechStop,
        ] {
            assert!(may_send(ORB_WINDOW, &command), "{command:?}");
        }
        let run = Command::ToolRun {
            plugin_id: jarvis_protocol::PluginId::new("jarvis.reminders"),
            tool: "reminders.done".into(),
            arguments: serde_json::json!({ "id": "rem-1" }),
            label: "C'est fait".into(),
        };
        assert!(!may_send(ORB_WINDOW, &run));
        // Nothing that starts or stops a conversation from the reduced window.
        assert!(!may_send(ORB_WINDOW, &Command::ListenStop));
        assert!(!may_send(
            ORB_WINDOW,
            &Command::TurnInterrupt {
                turn_id: jarvis_protocol::TurnId::new("turn-1"),
            }
        ));
        assert!(!may_send(ORB_WINDOW, &Command::Status));
        // Nor a screen or a page its menu does not offer.
        let show = |screen, page| Command::HudShow { screen, page };
        for command in [
            show(HudScreen::Orb, None),
            show(HudScreen::History, None),
            show(HudScreen::Settings, Some("privacy".to_owned())),
            show(HudScreen::Fullscreen, Some("privacy".to_owned())),
            Command::TurnSubmit { text: "x".into() },
            Command::VoiceOutput { enabled: false },
            Command::AutostartGet,
            Command::AutostartSet { enabled: true },
        ] {
            assert!(!may_send(ORB_WINDOW, &command), "{command:?}");
        }
        assert!(may_send(MAIN_WINDOW, &Command::Status));
    }
}
