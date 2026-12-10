//! A start with no window (JAR-189): the computer started Jarvis, which
//! waits in the notification area. The main window is made hidden and not
//! full screen (a system may show a window that fills the screen);
//! [`super::bring_back`] and the HUD's switch fill the screen when it comes
//! back.

use super::names::{MAIN_WINDOW, WayBack};
use super::reveal::AtStart;

/// Makes `config`'s main window start hidden, without the focus.
pub(crate) fn open_hidden(config: &mut tauri::Config) {
    for window in &mut config.app.windows {
        if window.label == MAIN_WINDOW {
            window.visible = false;
            window.focus = false;
            window.fullscreen = false;
        }
    }
}

/// Whether a start asked `hidden` must still show the main window: with no
/// icon in the notification area, nothing would bring it back.
fn must_show(hidden: bool, way_back: WayBack) -> bool {
    hidden && way_back == WayBack::None
}

/// What a start does with the main window (JAR-308): shown, unless the
/// start asked `hidden` and an icon in the notification area can bring it
/// back.
pub(crate) fn at_start(hidden: bool, way_back: WayBack) -> AtStart {
    if !hidden || must_show(hidden, way_back) {
        AtStart::Show
    } else {
        AtStart::StayHidden
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud_windows::names::ORB_WINDOW;

    fn config(text: &str) -> tauri::Config {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn a_hidden_start_opens_no_window() {
        for text in [
            include_str!("../../tauri.conf.json"),
            // macOS's windows replace the common ones whole.
            include_str!("../../tauri.macos.conf.json"),
        ] {
            let mut value: serde_json::Value =
                serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
            value["app"]["windows"] =
                serde_json::from_str::<serde_json::Value>(text).unwrap()["app"]["windows"].clone();
            let mut config = config(&value.to_string());
            open_hidden(&mut config);
            assert!(config.app.windows.iter().all(|window| !window.visible));
            let main = config
                .app
                .windows
                .iter()
                .find(|window| window.label == MAIN_WINDOW)
                .unwrap();
            assert!(!main.focus && !main.fullscreen);
        }
    }

    #[test]
    fn a_hidden_start_leaves_the_rest_of_the_windows() {
        let before = config(include_str!("../../tauri.conf.json"));
        let mut after = before.clone();
        open_hidden(&mut after);
        let orb = |config: &tauri::Config| {
            config
                .app
                .windows
                .iter()
                .find(|window| window.label == ORB_WINDOW)
                .cloned()
        };
        assert_eq!(orb(&before), orb(&after));
        assert_eq!(before.app.windows.len(), after.app.windows.len());
    }

    #[test]
    fn an_ordinary_start_shows_the_main_window_and_a_hidden_one_waits() {
        assert_eq!(at_start(false, WayBack::Tray), AtStart::Show);
        assert_eq!(at_start(false, WayBack::None), AtStart::Show);
        assert_eq!(at_start(true, WayBack::Tray), AtStart::StayHidden);
        assert_eq!(at_start(true, WayBack::None), AtStart::Show);
    }

    #[test]
    fn the_main_window_is_created_hidden_until_its_page_loads() {
        // Shown at creation, WebView2 paints white before the HUD (JAR-308).
        for text in [
            include_str!("../../tauri.conf.json"),
            // macOS's windows replace the common ones whole.
            include_str!("../../tauri.macos.conf.json"),
        ] {
            let mut value: serde_json::Value =
                serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
            value["app"]["windows"] =
                serde_json::from_str::<serde_json::Value>(text).unwrap()["app"]["windows"].clone();
            let config = config(&value.to_string());
            let main = config
                .app
                .windows
                .iter()
                .find(|window| window.label == MAIN_WINDOW)
                .unwrap();
            assert!(!main.visible);
        }
    }

    #[test]
    fn a_hidden_start_with_no_way_back_shows_the_window() {
        assert!(must_show(true, WayBack::None));
        assert!(!must_show(true, WayBack::Tray));
        assert!(!must_show(false, WayBack::None));
        assert!(!must_show(false, WayBack::Tray));
    }
}
