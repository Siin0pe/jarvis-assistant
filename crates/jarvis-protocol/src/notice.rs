//! Notices: what Jarvis tells the user without being asked, including the
//! notifications plugins send over MCP.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{NoticeId, PluginId};
use crate::tool::Localized;

/// How much a notice matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum NoticeLevel {
    /// Information.
    Info,
    /// Something went well.
    Success,
    /// Needs attention.
    Warning,
    /// Something failed.
    Error,
}

/// Something Jarvis tells the user without being asked: a plugin disabled
/// after three crashes, an update ready, a plugin's notification (a reminder
/// of `jarvis.reminders`, a new mail). Shown as a toast; said aloud when `spoken`, outside quiet hours,
/// voice on, once no turn runs and the user is not speaking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Notice {
    /// Identifier.
    pub id: NoticeId,
    /// The plugin it comes from, `None` for Jarvis itself.
    pub plugin_id: Option<PluginId>,
    /// How much it matters.
    pub level: NoticeLevel,
    /// The text, one or two sentences.
    pub text: String,
    /// Said aloud.
    pub spoken: bool,
    /// Buttons, for a plugin's notice: each runs one of its tools
    /// (`tool.run`), announced and validated like any call.
    pub actions: Vec<NoticeAction>,
}

/// A button on a plugin's notice, for example "C'est fait".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct NoticeAction {
    /// Button label.
    pub label: String,
    /// A tool of the same plugin.
    pub tool: String,
    /// Its arguments.
    pub arguments: serde_json::Value,
}

/// What a plugin sends to show a notice: params of the MCP notification
/// [`PLUGIN_NOTICE_METHOD`]. Needs the `notify` permission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginNotice {
    /// How much it matters.
    pub level: NoticeLevel,
    /// The text in each language, at most 300 characters in each: the core
    /// shows the one of the settings.
    pub text: Localized,
    /// Asks to say it aloud; the core still applies quiet hours and voice off.
    #[serde(default)]
    pub spoken: bool,
    /// Buttons, at most 3.
    #[serde(default)]
    pub actions: Vec<PluginNoticeAction>,
    /// The plugin's own key: a later notice with the same tag replaces this
    /// one, and [`PLUGIN_NOTICE_CLEAR_METHOD`] closes it.
    pub tag: Option<String>,
}

/// A button of a [`PluginNotice`], its label in each language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginNoticeAction {
    /// Button label, for example `{ en: "Done", fr: "C'est fait" }`.
    pub label: Localized,
    /// A tool of the same plugin.
    pub tool: String,
    /// Its arguments.
    pub arguments: serde_json::Value,
}

/// Params of [`PLUGIN_NOTICE_CLEAR_METHOD`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginNoticeClear {
    /// The tag of the notice to close.
    pub tag: String,
}

/// MCP notification a plugin sends to close its notice, for example once a
/// reminder was answered by voice.
pub const PLUGIN_NOTICE_CLEAR_METHOD: &str = "notifications/jarvis/notice_clear";

/// MCP notification a plugin sends to the core to show a [`PluginNotice`].
pub const PLUGIN_NOTICE_METHOD: &str = "notifications/jarvis/notice";

#[cfg(test)]
mod tests {
    use super::{NoticeLevel, PLUGIN_NOTICE_CLEAR_METHOD, PLUGIN_NOTICE_METHOD, PluginNoticeClear};

    #[test]
    fn a_notice_clear_carries_its_tag() {
        let clear = PluginNoticeClear {
            tag: "mail-42".into(),
        };
        assert_eq!(
            serde_json::to_value(&clear).unwrap(),
            serde_json::json!({ "tag": "mail-42" })
        );
    }

    #[test]
    fn the_plugin_notice_methods_are_the_mcp_names() {
        assert_eq!(PLUGIN_NOTICE_METHOD, "notifications/jarvis/notice");
        assert_eq!(
            PLUGIN_NOTICE_CLEAR_METHOD,
            "notifications/jarvis/notice_clear"
        );
    }

    #[test]
    fn a_notice_level_is_lowercase_on_the_wire() {
        assert_eq!(
            serde_json::to_value(NoticeLevel::Warning).unwrap(),
            serde_json::json!("warning")
        );
    }
}
