//! The lines under the clock: a function declares one in its manifest and
//! pushes what it shows with `notifications/jarvis/home_line`, in each
//! language. The core keeps one per source and cuts it; the HUD shows the
//! first three in the order of the settings.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

use crate::ids::PluginId;
use crate::tool::{Localized, ToolCall};
use crate::units::Timestamp;

/// The most characters a line's text or its marker holds; a longer one is
/// cut, never refused.
pub const HOME_LINE_TEXT_CHARS: usize = 300;

/// What a click on a line opens: declared in the function's manifest, never
/// given by the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HomeOpen {
    /// The function's window.
    Window,
    /// The function's credit link, as its manifest declares it.
    Credit,
}

/// A line under the clock, as a function sends it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HomeLine {
    /// An optional marker before the text, for example « 19:20 ».
    pub lead: Option<Localized>,
    /// The short text of the line, in each language. It comes from outside
    /// when the source shows one: never logged nor read as an instruction.
    pub text: Localized,
    /// When the line disappears, on the wall clock; `None` until the source
    /// sends another line or stops.
    pub until_ms: Option<Timestamp>,
    /// What a click opens; `None` for a line that is only read.
    pub open: Option<HomeOpen>,
}

/// Params of the MCP notification [`PLUGIN_HOME_LINE_METHOD`]. Needs the
/// `notify` permission and a manifest that declares its line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginHomeLine {
    /// The line; `None` when the function has none to show.
    pub line: Option<HomeLine>,
}

/// A line kept by the core: its source beside what it sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct HomeEntry {
    /// The source that declared and sent the line.
    pub source: PluginId,
    /// An optional marker before the text, for example « 19:20 ».
    pub lead: Option<Localized>,
    /// The short text of the line, in each language.
    pub text: Localized,
    /// When the line disappears, on the wall clock.
    pub until_ms: Option<Timestamp>,
    /// What a click opens.
    pub open: Option<HomeOpen>,
}

/// MCP notification a plugin sends to the core with a [`PluginHomeLine`].
pub const PLUGIN_HOME_LINE_METHOD: &str = "notifications/jarvis/home_line";

/// The tool call a connected source asks the core to allow before reading
/// its line under the clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeLineRequest {
    /// The server tool to call.
    pub tool: &'static str,
    /// Its JSON arguments.
    pub arguments: serde_json::Value,
}

/// A connected source that builds its line under the clock without the model
/// (ADR-0210).
#[async_trait]
pub trait HomeLineSource: Send + Sync {
    /// The call the core must allow through its gate before reading the line;
    /// `None` when the server does not offer the tool.
    fn request(&self) -> Option<HomeLineRequest>;

    /// Reads the line still to show after `now`, using the gate-approved
    /// `call` built from [`request`](Self::request).
    ///
    /// Returns `None` when nothing qualifies, when the server fails, returns
    /// unreadable data or asks an approval, or when `cancel` fires.
    /// Cancel safe.
    async fn line(
        &self,
        call: &ToolCall,
        now: Timestamp,
        cancel: CancellationToken,
    ) -> Option<HomeLine>;
}

#[cfg(test)]
mod tests {
    use super::{HomeLine, HomeOpen, PLUGIN_HOME_LINE_METHOD, PluginHomeLine};
    use crate::tool::Localized;
    use crate::units::Timestamp;

    #[test]
    fn a_pushed_line_is_camel_case_and_refuses_unknown_fields() {
        let value = serde_json::json!({ "line": {
            "lead": { "en": "19:20", "fr": "19:20" },
            "text": { "en": "Call Alex", "fr": "Appeler Alex" },
            "untilMs": 42,
            "open": "window"
        } });
        let pushed: PluginHomeLine = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(&pushed).unwrap(), value);
        let pushed = PluginHomeLine {
            line: Some(HomeLine {
                lead: Some(Localized::new("19:20")),
                text: Localized::new("Call Alex"),
                until_ms: Some(Timestamp::new(42)),
                open: Some(HomeOpen::Credit),
            }),
        };
        assert_eq!(
            serde_json::to_value(&pushed).unwrap()["line"]["open"],
            "credit"
        );
        for extra in [
            serde_json::json!({ "line": null, "extra": 1 }),
            serde_json::json!({ "line": {
                "lead": null,
                "text": { "en": "x" },
                "untilMs": null,
                "open": null,
                "extra": 1
            } }),
        ] {
            assert!(serde_json::from_value::<PluginHomeLine>(extra).is_err());
        }
        assert_eq!(PLUGIN_HOME_LINE_METHOD, "notifications/jarvis/home_line");
    }

    #[test]
    fn a_line_without_its_optional_fields_is_read() {
        let pushed: PluginHomeLine =
            serde_json::from_value(serde_json::json!({ "line": { "text": { "en": "x" } } }))
                .unwrap();
        let line = pushed.line.unwrap();
        assert_eq!(line.lead, None);
        assert_eq!(line.until_ms, None);
        assert_eq!(line.open, None);
    }
}
