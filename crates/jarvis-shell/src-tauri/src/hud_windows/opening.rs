//! What a start opens. Started by the computer (`--hidden`), Jarvis opens
//! reduced: the orb is made visible in the configuration, so its window is
//! created shown without the focus, where a later `show` could take it from
//! the application in use (ADR-0113). The main window is made not full
//! screen then (a system may show a window that fills the screen);
//! [`super::bring_back`] and the HUD's switch fill the screen when it comes
//! back.

use jarvis_protocol::{DisplaySettings, OnboardingState};

use super::display;
use super::names::{MAIN_WINDOW, ORB_WINDOW, WayBack};
use super::reveal::AtStart;

/// What a start opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opening {
    /// The main window: the user started Jarvis.
    FullScreen,
    /// The orb alone: the computer started Jarvis.
    Orb,
    /// No window: the computer started Jarvis while the first-launch journey
    /// is open.
    Nothing,
}

impl Opening {
    /// What a start asked `hidden` opens, `journey` being where the
    /// first-launch journey stands.
    pub(crate) fn of(hidden: bool, journey: Option<&OnboardingState>) -> Self {
        let journey_open = journey.is_some_and(|journey| journey.open);
        match (hidden, journey_open) {
            (false, _) => Self::FullScreen,
            (true, false) => Self::Orb,
            (true, true) => Self::Nothing,
        }
    }

    /// Makes `config`'s windows start as this opening and the settings
    /// « Affichage » ask.
    pub(crate) fn prepare(self, config: &mut tauri::Config, settings: &DisplaySettings) {
        for window in &mut config.app.windows {
            if window.label == MAIN_WINDOW {
                display::prepare(settings, window);
                if self != Self::FullScreen {
                    window.visible = false;
                    window.focus = false;
                    window.fullscreen = false;
                }
            } else if window.label == ORB_WINDOW && self != Self::FullScreen {
                window.visible = self == Self::Orb;
                window.focus = false;
            }
        }
    }

    /// What this start does with the main window: kept hidden while the orb
    /// or the notification area's icon can bring it back.
    pub(crate) fn main_window(self, way_back: WayBack) -> AtStart {
        match (self, way_back) {
            (Self::FullScreen, _) | (Self::Nothing, WayBack::None) => AtStart::Show,
            (Self::Orb, _) | (Self::Nothing, WayBack::Tray) => AtStart::StayHidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::CommandOutcome;
    use jarvis_protocol::mock::outcomes;
    use tauri::utils::config::WindowConfig;

    use super::{
        AtStart, DisplaySettings, MAIN_WINDOW, ORB_WINDOW, OnboardingState, Opening, WayBack,
    };

    /// The configuration of each system: macOS's windows replace the common
    /// ones whole.
    fn configs() -> [tauri::Config; 2] {
        [
            include_str!("../../tauri.conf.json"),
            include_str!("../../tauri.macos.conf.json"),
        ]
        .map(|text| {
            let mut value: serde_json::Value =
                serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
            value["app"]["windows"] =
                serde_json::from_str::<serde_json::Value>(text).unwrap()["app"]["windows"].clone();
            serde_json::from_value(value).unwrap()
        })
    }

    fn window<'a>(config: &'a tauri::Config, label: &str) -> &'a WindowConfig {
        config
            .app
            .windows
            .iter()
            .find(|window| window.label == label)
            .unwrap()
    }

    fn journey(open: bool) -> OnboardingState {
        let CommandOutcome::Onboarding { mut onboarding } = outcomes::onboarding() else {
            unreachable!("the mock of `onboarding.get` answers the journey");
        };
        onboarding.open = open;
        onboarding
    }

    #[test]
    fn the_computer_opens_the_orb_and_the_user_the_full_screen() {
        let closed = journey(false);
        assert_eq!(Opening::of(true, Some(&closed)), Opening::Orb);
        assert_eq!(Opening::of(true, None), Opening::Orb);
        assert_eq!(Opening::of(false, Some(&closed)), Opening::FullScreen);
        assert_eq!(
            Opening::of(false, Some(&journey(true))),
            Opening::FullScreen
        );
    }

    #[test]
    fn an_unfinished_journey_opens_no_window_with_the_computer() {
        assert_eq!(Opening::of(true, Some(&journey(true))), Opening::Nothing);
    }

    #[test]
    fn a_start_with_the_computer_creates_the_orb_shown_without_the_focus() {
        for mut config in configs() {
            Opening::Orb.prepare(&mut config, &DisplaySettings::default());
            let orb = window(&config, ORB_WINDOW);
            assert!(orb.visible && !orb.focus);
            let main = window(&config, MAIN_WINDOW);
            assert!(!main.visible && !main.focus && !main.fullscreen);
        }
    }

    #[test]
    fn a_start_during_the_journey_creates_no_visible_window() {
        for mut config in configs() {
            Opening::Nothing.prepare(&mut config, &DisplaySettings::default());
            assert!(config.app.windows.iter().all(|window| !window.visible));
            let main = window(&config, MAIN_WINDOW);
            assert!(!main.focus && !main.fullscreen);
        }
    }

    #[test]
    fn a_start_by_hand_changes_no_window() {
        for before in configs() {
            let mut after = before.clone();
            Opening::FullScreen.prepare(&mut after, &DisplaySettings::default());
            assert_eq!(before.app.windows, after.app.windows);
        }
    }

    #[test]
    fn the_main_window_is_created_hidden_until_its_page_loads() {
        // Shown at creation, WebView2 paints white before the HUD.
        for config in configs() {
            assert!(!window(&config, MAIN_WINDOW).visible);
        }
    }

    #[test]
    fn only_a_start_by_hand_shows_the_main_window_while_something_brings_it_back() {
        for way_back in [WayBack::Tray, WayBack::None] {
            assert_eq!(Opening::FullScreen.main_window(way_back), AtStart::Show);
            // The orb's click and its menu open the full screen.
            assert_eq!(Opening::Orb.main_window(way_back), AtStart::StayHidden);
        }
        assert_eq!(
            Opening::Nothing.main_window(WayBack::Tray),
            AtStart::StayHidden
        );
    }

    #[test]
    fn a_start_with_no_window_and_no_icon_shows_the_main_window() {
        assert_eq!(Opening::Nothing.main_window(WayBack::None), AtStart::Show);
    }
}
