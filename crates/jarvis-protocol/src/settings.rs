//! Core settings, notifications and updates (spec §6.5 settings screen,
//! EF-17, EF-28, §6.8).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{NoticeId, PluginId};
use crate::voice::Lang;

/// Hours during which nothing is said aloud: notices are only shown. Minutes since midnight, local time; `start > end` spans midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct QuietHours {
    /// Start, 0 to 1439.
    pub start_min: u16,
    /// End, 0 to 1439.
    pub end_min: u16,
}

/// Settings of Jarvis itself, in `config.toml` (`settings.get`,
/// `settings.update`). Plugins have their own (`plugin.settings`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CoreSettings {
    /// Version of the settings; `settings.update` is refused with
    /// `conflict` when it is not the current one.
    pub revision: u32,
    /// Language of the answers to typed requests; a spoken request is
    /// answered in the language it was said in (EF-03).
    pub language: Lang,
    /// Silence before an active conversation pauses (EF-28), 8 000 by default.
    pub idle_timeout_ms: u32,
    /// After Jarvis spoke (an answer, "Je continue ?", a reminder), how long
    /// it keeps listening without the wake word, 6 000 by default.
    pub follow_up_ms: u32,
    /// Wake word sensitivity, 0 to 100 (§6.1).
    pub wake_threshold: u8,
    /// Microphone, by `AudioDevice::id`; `None` follows the system default.
    pub input_device: Option<String>,
    /// Piper voice by language; a missing one uses the bundled default.
    pub voices: BTreeMap<Lang, String>,
    /// Thinking mode of the model (§6.2): slower, better on hard requests.
    pub thinking: bool,
    /// When nothing is said aloud.
    pub quiet_hours: Option<QuietHours>,
    /// Check for updates every 6 hours (§6.8).
    pub auto_update_check: bool,
    /// Fewer animations in the HUD (ENF-07); the system setting also counts.
    pub reduced_motion: bool,
}

impl Default for CoreSettings {
    fn default() -> Self {
        Self {
            revision: 0,
            language: Lang::Fr,
            idle_timeout_ms: 8_000,
            follow_up_ms: 6_000,
            wake_threshold: 50,
            input_device: None,
            voices: BTreeMap::new(),
            thinking: false,
            quiet_hours: None,
            auto_update_check: true,
            reduced_motion: false,
        }
    }
}

/// A microphone (`audio.devices`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AudioDevice {
    /// Stable identifier, for `CoreSettings::input_device`.
    pub id: String,
    /// Name shown to the user.
    pub name: String,
    /// The system default.
    pub is_default: bool,
}

/// How much a notice matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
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
#[serde(rename_all = "camelCase")]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PluginNotice {
    /// How much it matters.
    pub level: NoticeLevel,
    /// The text, at most 300 characters.
    pub text: String,
    /// Asks to say it aloud; the core still applies quiet hours and voice off.
    #[serde(default)]
    pub spoken: bool,
    /// Buttons, at most 3.
    #[serde(default)]
    pub actions: Vec<NoticeAction>,
    /// The plugin's own key: a later notice with the same tag replaces this
    /// one, and [`PLUGIN_NOTICE_CLEAR_METHOD`] closes it.
    pub tag: Option<String>,
}

/// Params of [`PLUGIN_NOTICE_CLEAR_METHOD`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PluginNoticeClear {
    /// The tag of the notice to close.
    pub tag: String,
}

/// MCP notification a plugin sends to close its notice, for example once a
/// reminder was answered by voice.
pub const PLUGIN_NOTICE_CLEAR_METHOD: &str = "notifications/jarvis/notice_clear";

/// MCP notification a plugin sends to the core to show a [`PluginNotice`].
pub const PLUGIN_NOTICE_METHOD: &str = "notifications/jarvis/notice";

/// Key of the MCP `_meta` field carrying the turn id on every `tools/call`,
/// so a plugin's logs join the core's (ENF-10).
pub const MCP_META_TURN_ID: &str = "jarvis/turnId";

/// Where the update of Jarvis stands (§6.8). Downloaded in the background,
/// installed at restart, never during a turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "phase",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum UpdateState {
    /// Nothing to install.
    UpToDate {
        /// Last check, in milliseconds since the Unix epoch.
        checked_at_ms: Option<u64>,
    },
    /// Checking.
    Checking,
    /// A version is downloading.
    Downloading {
        /// The new version.
        version: String,
        /// Bytes downloaded.
        done_bytes: u64,
        /// Size, when known.
        total_bytes: Option<u64>,
    },
    /// Downloaded and verified: installed at the next restart, or now by
    /// `update.install`.
    Ready {
        /// The new version.
        version: String,
        /// Release notes, Markdown.
        notes: String,
    },
    /// Just installed: sent once, at the first start of the new version,
    /// so the HUD shows the notes.
    Installed {
        /// The installed version.
        version: String,
        /// Release notes, Markdown.
        notes: String,
    },
    /// The check or the download failed; retried at the next check.
    Failed {
        /// What went wrong.
        reason: String,
    },
}

/// A view of the HUD that Jarvis can open (`ui.show`), for example on
/// "Jarvis, plein écran".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "view",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum HudView {
    /// Orb only.
    Orb,
    /// Full screen.
    Fullscreen,
    /// The settings, at a page if given (`model`, `voice`, `plugins`…).
    Settings {
        /// The page.
        page: Option<String>,
    },
    /// The history.
    History,
    /// A plugin's widget.
    Widget {
        /// The plugin.
        plugin_id: PluginId,
        /// The widget.
        widget_id: String,
    },
}
