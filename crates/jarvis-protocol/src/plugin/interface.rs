//! What a plugin adds to the HUD (spec §6.4): its `[front.window]`.
//!
//! A plugin injects no HTML into the HUD and writes no privacy promise in
//! Jarvis's name: its window is its own page in a sandboxed frame, and no
//! type here carries a privacy line.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// `[front]` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct FrontSurface {
    /// The plugin's window (`[front.window]`): its icon in the full
    /// screen's bar of functions opens it, over the full screen, while the
    /// plugin is on.
    #[serde(default)]
    #[ts(optional)]
    pub window: Option<PluginWindow>,
}

/// A window whose content the plugin builds: its page, loaded in a
/// sandboxed frame of its own origin, with its own CSP. The page only runs
/// its own plugin's tools (`tool.run`, judged by the gate like any call) and
/// hears only their results and when its plugin's data may have changed
/// (ADR-0093).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PluginWindow {
    /// The page, relative to the plugin's folder, in a folder of its own
    /// (`window/index.html`): that folder is what the HUD serves, nothing
    /// above it.
    pub page: String,
}

impl PluginWindow {
    /// The folder of the page, served whole, and the page's path in it:
    /// `("window", "index.html")` for `window/index.html`. `None` for a page
    /// with no folder of its own.
    #[must_use]
    pub fn split(&self) -> Option<(&str, &str)> {
        self.page.rsplit_once('/')
    }
}
