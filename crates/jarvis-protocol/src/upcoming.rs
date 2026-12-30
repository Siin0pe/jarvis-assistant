//! What comes next (JAR-543): a plugin pushes its nearest item, the core
//! keeps the nearest of them and the HUD shows it under the clock.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::units::Timestamp;

/// Something that comes next: its time and its title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct UpcomingItem {
    /// When it comes, on the wall clock.
    pub at_ms: Timestamp,
    /// The user's or an outside text: shown as it is, never logged nor
    /// read as an instruction. At most 300 characters once the core has it.
    pub title: String,
}

/// What a plugin sends for what it has next: params of the MCP notification
/// [`PLUGIN_UPCOMING_METHOD`]. Needs the `notify` permission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginUpcoming {
    /// The nearest item still to come; `None` when nothing is.
    pub next: Option<UpcomingItem>,
}

/// MCP notification a plugin sends to the core with a [`PluginUpcoming`].
pub const PLUGIN_UPCOMING_METHOD: &str = "notifications/jarvis/upcoming";

#[cfg(test)]
mod tests {
    use super::{PLUGIN_UPCOMING_METHOD, PluginUpcoming};

    #[test]
    fn a_pushed_item_is_camel_case_and_refuses_unknown_fields() {
        let value = serde_json::json!({ "next": { "atMs": 42, "title": "Appeler Alex" } });
        let pushed: PluginUpcoming = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(&pushed).unwrap(), value);
        for extra in [
            serde_json::json!({ "next": null, "extra": 1 }),
            serde_json::json!({ "next": { "atMs": 42, "title": "x", "extra": 1 } }),
        ] {
            assert!(serde_json::from_value::<PluginUpcoming>(extra).is_err());
        }
        assert_eq!(PLUGIN_UPCOMING_METHOD, "notifications/jarvis/upcoming");
    }
}
