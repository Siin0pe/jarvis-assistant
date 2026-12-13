//! The screens `hud.show` opens.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::event::HudView;

/// A screen of the HUD that `hud.show` opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum HudScreen {
    /// Orb only.
    Orb,
    /// Full screen.
    Fullscreen,
    /// The settings.
    Settings,
    /// The history.
    History,
    /// Closes the settings or the history: back to the full screen or the
    /// orb, the one they were opened from.
    Back,
}

impl HudScreen {
    /// The view `ui.show` carries for this screen at `page`; `None` when a
    /// page is given to a screen other than the settings.
    #[must_use]
    pub fn view(self, page: Option<String>) -> Option<HudView> {
        match (self, page) {
            (Self::Settings, page) => Some(HudView::Settings { page }),
            (_, Some(_)) => None,
            (Self::Orb, None) => Some(HudView::Orb),
            (Self::Fullscreen, None) => Some(HudView::Fullscreen),
            (Self::History, None) => Some(HudView::History),
            (Self::Back, None) => Some(HudView::Back),
        }
    }
}
