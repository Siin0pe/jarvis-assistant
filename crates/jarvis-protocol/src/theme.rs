//! The HUD's theme (`theme.select`, `theme.changed`): a plugin's colors
//! over the Jarvis ones, and dark or light.

use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::PluginId;

/// Dark or light: which of the HUD's two sets of colors applies.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    TS,
    WireName,
)]
#[serde(rename_all = "snake_case")]
#[wire_name(all = "ALL")]
#[ts(export)]
pub enum Appearance {
    /// The mockups' colors, the default.
    #[default]
    Dark,
    /// The light set of the same tokens (« Thème clair »).
    Light,
}

/// The theme in use, recorded in `config.toml` (`theme`) and kept across a
/// restart.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Theme {
    /// The plugin whose `[interface] tokens` apply over the Jarvis colors,
    /// `None` for the Jarvis colors alone.
    #[serde(deserialize_with = "crate::required::option")]
    pub plugin_id: Option<PluginId>,
    /// Dark or light.
    pub appearance: Appearance,
}

#[cfg(test)]
mod tests {
    use super::{Appearance, Theme};

    #[test]
    fn the_default_theme_is_dark_and_jarvis() {
        assert_eq!(
            Theme::default(),
            Theme {
                plugin_id: None,
                appearance: Appearance::Dark,
            }
        );
        assert_eq!(Appearance::default(), Appearance::Dark);
    }

    #[test]
    fn an_appearance_is_lowercase_on_the_wire() {
        assert_eq!(
            serde_json::to_value(Appearance::Light).unwrap(),
            serde_json::json!("light")
        );
    }
}
