use std::cell::{Cell, RefCell};

use super::{
    Closing, Command, DisplayMode, HudPresence, HudScreen, HudWindow, Look, MAIN_WINDOW,
    ORB_WINDOW, WindowAction, action, bring_back, look, may_send, reduce, restore,
};

/// A window that keeps its state and logs what is done to it, refusing
/// full screen when `refuses` says so.
#[derive(Default)]
struct FakeWindow {
    log: RefCell<Vec<&'static str>>,
    shown: Cell<bool>,
    minimized: Cell<bool>,
    refuses: bool,
    /// The last value given to its page, `None` until it gets one.
    page: Cell<Option<bool>>,
    /// How many times its page was told, refused tells included.
    tells: Cell<usize>,
    /// How many of those tells its page refuses before accepting one.
    page_refusals: Cell<usize>,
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
    fn set_page_visible(&self, visible: bool) -> Result<(), String> {
        self.tells.set(self.tells.get() + 1);
        if self.page_refusals.get() > 0 {
            self.page_refusals.set(self.page_refusals.get() - 1);
            return Err("refused".to_owned());
        }
        self.page.set(Some(visible));
        Ok(())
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
fn closing_the_main_window_shows_the_orb_then_hides_the_main_window() {
    let (main, orb, presence) = hud();
    reduce(&main, Some(&orb), Some(&presence));
    assert_eq!(*orb.log.borrow(), ["show"]);
    assert_eq!(*main.log.borrow(), ["hide"]);
    assert_eq!(orb.page.get(), Some(true));
    assert_eq!(main.page.get(), Some(false));
    assert!(presence.on_screen(ORB_WINDOW) && !presence.on_screen(MAIN_WINDOW));
    assert!(presence.is_visible());
}

#[test]
fn a_start_with_the_computer_counts_the_orb_seen_at_once() {
    let (main, orb) = (FakeWindow::default(), FakeWindow::shown());
    let presence = HudPresence::new();
    look_both(&main, &orb, &presence);
    presence.set(ORB_WINDOW, true);
    assert!(presence.is_visible());
    assert_eq!(orb.page.get(), None, "its page already draws");
    assert_eq!(main.page.get(), Some(false));
    // Nothing shows or focuses a window.
    assert!(main.log.borrow().is_empty() && orb.log.borrow().is_empty());
}

#[test]
fn the_main_window_stays_while_the_orb_cannot_show() {
    let (main, _orb, presence) = hud();
    reduce(&main, None, Some(&presence));
    assert!(main.log.borrow().is_empty());
    assert!(main.shown.get());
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
    assert_eq!(bring_back(&main, DisplayMode::Fullscreen), Ok(()));
    assert_eq!(*main.log.borrow(), ["show", "unminimize", "fill", "focus"]);
    assert!(main.shown.get() && !main.minimized.get());
}

#[test]
fn a_main_window_not_in_full_screen_comes_back_as_it_was() {
    for mode in [DisplayMode::Borderless, DisplayMode::Windowed] {
        let main = FakeWindow::default();
        assert_eq!(bring_back(&main, mode), Ok(()));
        assert_eq!(*main.log.borrow(), ["show", "unminimize", "focus"]);
    }
}

#[test]
fn a_look_tells_a_window_that_comes_on_screen_once() {
    let main = FakeWindow::default();
    // Both windows count as on screen until they are looked at.
    let presence = HudPresence::new();
    assert_eq!(look(MAIN_WINDOW, &main, &presence), Some(Look::Left));
    assert_eq!(look(MAIN_WINDOW, &main, &presence), None);
    main.shown.set(true);
    assert_eq!(look(MAIN_WINDOW, &main, &presence), Some(Look::Came));
    assert_eq!(
        look(MAIN_WINDOW, &main, &presence),
        None,
        "it was there already"
    );
    main.minimized.set(true);
    assert_eq!(look(MAIN_WINDOW, &main, &presence), Some(Look::Left));
}

#[test]
fn a_refused_full_screen_still_brings_the_main_window_back() {
    let main = FakeWindow {
        refuses: true,
        ..FakeWindow::default()
    };
    assert_eq!(bring_back(&main, DisplayMode::Fullscreen), Ok(()));
    assert_eq!(*main.log.borrow(), ["show", "unminimize", "fill", "focus"]);
}

#[test]
fn a_request_to_close_the_main_window_brings_the_orb_back() {
    assert_eq!(
        action(MAIN_WINDOW, Closing::Requested),
        WindowAction::Reduce
    );
}

#[test]
fn only_the_main_window_gone_ends_jarvis() {
    assert_eq!(action(MAIN_WINDOW, Closing::Destroyed), WindowAction::Exit);
    assert_eq!(action(ORB_WINDOW, Closing::Destroyed), WindowAction::None);
}

#[test]
fn a_request_to_close_the_orb_changes_nothing() {
    assert_eq!(action(ORB_WINDOW, Closing::Requested), WindowAction::Stay);
}

#[test]
fn a_request_to_close_either_window_keeps_it() {
    for label in [MAIN_WINDOW, ORB_WINDOW] {
        assert!(action(label, Closing::Requested).keeps_the_window());
    }
    assert!(!action(MAIN_WINDOW, Closing::Destroyed).keeps_the_window());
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
    // The orb's menu: its screens, its listening items, the voice.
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
        Command::VoiceOutput { enabled: false },
        Command::VoiceOutput { enabled: true },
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
        Command::typed("x".into()),
        Command::VoicePtt { pressed: true },
        Command::AutostartGet,
        Command::DisplayScreens,
        Command::AutostartSet { enabled: true },
        Command::FolderOpen {
            folder: jarvis_protocol::JarvisFolder::Data,
        },
    ] {
        assert!(!may_send(ORB_WINDOW, &command), "{command:?}");
    }
    assert!(may_send(MAIN_WINDOW, &Command::Status));
}

#[test]
fn a_minimized_window_s_page_stops_drawing_and_draws_again_once_shown() {
    let (main, orb, presence) = hud();
    // The shell looked at both: the shown main window draws by default, the
    // hidden orb's page was stopped.
    assert_ne!(main.page.get(), Some(false));
    assert_eq!(orb.page.get(), Some(false));
    main.minimized.set(true);
    look_both(&main, &orb, &presence);
    assert_eq!(main.page.get(), Some(false));
    main.minimized.set(false);
    look_both(&main, &orb, &presence);
    assert_eq!(main.page.get(), Some(true));
}

#[test]
fn a_page_is_told_only_when_its_window_s_state_changes() {
    let (main, orb, presence) = hud();
    // The main window starts on screen, as its page does: nothing to say.
    assert_eq!(main.tells.get(), 0);
    // The orb starts hidden: told once, and not again by later looks.
    assert_eq!(orb.tells.get(), 1);
    look_both(&main, &orb, &presence);
    look_both(&main, &orb, &presence);
    assert_eq!(orb.tells.get(), 1);
    main.minimized.set(true);
    look_both(&main, &orb, &presence);
    assert_eq!(main.tells.get(), 1);
}

#[test]
fn a_page_that_refused_its_state_is_told_again_at_the_next_look() {
    let orb = FakeWindow {
        page_refusals: Cell::new(1),
        ..FakeWindow::default()
    };
    let presence = HudPresence::new();
    // What its page says of itself; the hidden window is not on screen.
    presence.set(ORB_WINDOW, true);

    // The hidden orb's page refuses its first tell (the startup case of
    // `tauri.conf.json`'s `visible: false`).
    look(ORB_WINDOW, &orb, &presence);
    assert_eq!(orb.tells.get(), 1);
    assert_eq!(orb.page.get(), None);
    // The next look asks again, and the state is recorded only once the page
    // was told.
    look(ORB_WINDOW, &orb, &presence);
    assert_eq!(orb.tells.get(), 2);
    assert_eq!(orb.page.get(), Some(false));
    assert!(!presence.on_screen(ORB_WINDOW));
    // Told again now: nothing more to say.
    look(ORB_WINDOW, &orb, &presence);
    assert_eq!(orb.tells.get(), 2);
}

#[test]
fn a_hidden_main_window_s_page_stops_drawing_at_once() {
    let (main, orb, presence) = hud();
    reduce(&main, Some(&orb), Some(&presence));
    // GTK hides the window after `hide` returns, so its page is told now.
    assert_eq!(main.page.get(), Some(false));
}

#[test]
fn a_window_brought_back_draws_again() {
    let main = FakeWindow::default();
    assert_eq!(bring_back(&main, DisplayMode::Fullscreen), Ok(()));
    assert_eq!(main.page.get(), Some(true));
}

#[test]
fn a_second_launch_brings_the_first_window_back_and_hides_the_orb() {
    let (main, orb) = (FakeWindow::default(), FakeWindow::shown());
    main.minimized.set(true);
    restore(Some(&main), Some(&orb), DisplayMode::Fullscreen);
    assert_eq!(*main.log.borrow(), ["show", "unminimize", "fill", "focus"]);
    assert_eq!(main.page.get(), Some(true));
    assert_eq!(*orb.log.borrow(), ["hide"]);
    assert_eq!(orb.page.get(), Some(false));
}

#[test]
fn the_orb_stays_when_there_is_no_main_window_to_bring_back() {
    let orb = FakeWindow::shown();
    restore(None, Some(&orb), DisplayMode::Fullscreen);
    assert!(orb.shown.get() && orb.log.borrow().is_empty());
}

#[test]
fn no_window_takes_the_browsers_shortcuts() {
    // F5, Ctrl+R, Ctrl+P: WebView2's `AreBrowserAcceleratorKeysEnabled`.
    let config: tauri::Config =
        serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
    assert_eq!(config.app.windows.len(), 2);
    assert!(
        config
            .app
            .windows
            .iter()
            .all(|window| !window.browser_accelerator_keys)
    );
}
