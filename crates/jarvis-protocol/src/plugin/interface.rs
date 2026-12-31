//! What a plugin adds to the HUD (spec §6.4): its `[front.window]` and the
//! line it declares under the clock (`[home]`).
//!
//! A plugin injects no HTML into the HUD and writes no privacy promise in
//! Jarvis's name: its window is its own page in a sandboxed frame, and no
//! type here carries a privacy line.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::value::MapAccessDeserializer;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use crate::tool::Localized;

/// A text written as one English string, as a plugin without translations
/// does, or as a table per language.
pub(super) fn english_or_table<'de, D>(deserializer: D) -> Result<Localized, D::Error>
where
    D: Deserializer<'de>,
{
    struct Text;

    impl<'de> Visitor<'de> for Text {
        type Value = Localized;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a string or a table of texts per language")
        }

        fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Localized, E> {
            Ok(Localized::new(text))
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Localized, A::Error> {
            Localized::deserialize(MapAccessDeserializer::new(map))
        }
    }

    deserializer.deserialize_any(Text)
}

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

/// `[home]` section: the line a function puts under the clock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct HomeSurface {
    /// The function has a line: it may send it with
    /// `notifications/jarvis/home_line`, under the `notify` right.
    #[serde(default)]
    pub line: bool,
    /// The credit its line links to, as its licence asks: https only, never
    /// from the message.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub credit: Option<HomeCredit>,
    /// A tool the core reads its line from with `HomeWatch`, under the
    /// « Toujours » rule of that tool: for a plugin whose line needs a short
    /// token it only gets at a call.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub read: Option<HomeRead>,
}

/// How a plugin's line is read in the background: the tool and its
/// arguments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct HomeRead {
    /// The tool whose result gives the line.
    pub tool: String,
    /// Its arguments, as `{"orderBy": "startTime"}`.
    pub arguments: BTreeMap<String, String>,
}

/// The credit a function's line links to: an https address and the text
/// shown for it, in each language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct HomeCredit {
    /// What the link says, for example « Données : Example.org (CC BY 4.0) ».
    #[serde(deserialize_with = "english_or_table")]
    pub text: Localized,
    /// The `https` address the line opens.
    pub url: String,
}
