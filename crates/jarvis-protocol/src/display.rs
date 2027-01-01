//! Where and how large Jarvis's main window is: the settings « Affichage »
//! (`CoreSettings::display`) and the screens they choose from
//! (`display.screens`, ADR-0247).

use std::num::NonZeroU32;

use crate::ids::PluginId;
use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How the main window takes its screen.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS, WireName,
)]
#[serde(rename_all = "camelCase")]
#[wire_name(all = "ALL")]
#[ts(export)]
pub enum DisplayMode {
    /// The whole screen, over the task bar; the default.
    #[default]
    Fullscreen,
    /// The screen without its task bar or dock, in a window with no frame.
    Borderless,
    /// A window with its frame, which the user moves and resizes.
    Windowed,
}

/// A size in the screen's own pixels, never empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PixelSize {
    /// Its width.
    pub width: NonZeroU32,
    /// Its height.
    pub height: NonZeroU32,
}

impl PixelSize {
    /// `width` by `height`, or `None` when one of them is 0.
    #[must_use]
    pub const fn new(width: u32, height: u32) -> Option<Self> {
        match (NonZeroU32::new(width), NonZeroU32::new(height)) {
            (Some(width), Some(height)) => Some(Self { width, height }),
            _ => None,
        }
    }
}

/// The settings « Affichage » of the main window. The reduced window follows
/// the screen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DisplaySettings {
    /// How the main window takes its screen.
    pub mode: DisplayMode,
    /// The screen, by [`ScreenInfo::id`]; `None` follows the system's
    /// primary one, which also stands in for a screen that is unplugged.
    #[serde(deserialize_with = "crate::required::option")]
    pub screen: Option<String>,
    /// The resolution Jarvis is drawn for when it takes the whole screen:
    /// a smaller one than the screen's enlarges everything he shows. The
    /// system's own resolution never changes. `None` is the screen's.
    #[serde(deserialize_with = "crate::required::option")]
    pub resolution: Option<PixelSize>,
    /// The inner size [`DisplayMode::Windowed`] opens at; `None` is the
    /// size Jarvis is designed for.
    #[serde(deserialize_with = "crate::required::option")]
    pub window_size: Option<PixelSize>,
    /// The sources whose line under the clock is hidden, for a shared
    /// screen. A source left out is shown; a hidden connected source is
    /// not read online. It grants no right.
    pub hidden_home_lines: Vec<PluginId>,
    /// Leaves only the orb, the request and the answer on the full screen,
    /// with what asks for the user.
    pub minimal_view: bool,
}

/// A screen of the computer (`display.screens`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ScreenInfo {
    /// The system's name for it, for [`DisplaySettings::screen`]; unique in
    /// one answer.
    pub id: String,
    /// Its resolution.
    pub size: PixelSize,
    /// The system's primary screen.
    pub primary: bool,
    /// The screen Jarvis takes now: the one the settings choose, or the one
    /// that stands in for it. One screen of an answer is.
    pub current: bool,
    /// The smaller resolutions Jarvis can be drawn for on it, largest first.
    pub resolutions: Vec<PixelSize>,
    /// The window sizes that fit on it, largest first.
    pub window_sizes: Vec<PixelSize>,
}

#[cfg(test)]
mod tests {
    use super::{DisplaySettings, PixelSize};

    #[test]
    fn an_empty_size_does_not_exist() {
        assert_eq!(PixelSize::new(0, 1080), None);
        assert_eq!(PixelSize::new(1920, 0), None);
        let empty = serde_json::json!({ "width": 1920, "height": 0 });
        assert!(serde_json::from_value::<PixelSize>(empty).is_err());
    }

    #[test]
    fn the_default_is_the_primary_screen_filled_at_its_own_resolution() {
        assert_eq!(
            serde_json::to_value(DisplaySettings::default()).unwrap(),
            serde_json::json!({
                "mode": "fullscreen",
                "screen": null,
                "resolution": null,
                "windowSize": null,
                "hiddenHomeLines": [],
                "minimalView": false,
            })
        );
    }
}
