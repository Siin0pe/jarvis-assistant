//! The core tool `ui.show`: the model opens a HUD view, for « Jarvis, plein
//! écran ». The agent loop offers it and checks its arguments; the
//! orchestrator publishes `ui.show` when it relays the allowed call. Both
//! read the tool's contract here, so neither depends on the other.

use jarvis_protocol::{CORE_PLUGIN, HudView, ToolCall, ToolSpec};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::json;

/// Name of the core tool that opens a HUD view.
pub(crate) const UI_SHOW: &str = "ui.show";

/// The arguments of `ui.show`, parsed strictly: the model's output is
/// untrusted (ADR-0007). The same fields as [`spec`]'s schema.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    view: View,
    page: Option<String>,
}

/// The views the model may open.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum View {
    Orb,
    Fullscreen,
    Settings,
    History,
}

/// The tool as the model sees it.
pub(crate) fn spec() -> ToolSpec {
    ToolSpec {
        name: UI_SHOW.to_owned(),
        description: "Open a view of the HUD: the orb, full screen, the settings or the history."
            .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "view": { "type": "string", "enum": ["orb", "fullscreen", "settings", "history"] },
                "page": { "type": "string", "description": "Settings page, for example model or voice." },
            },
            "required": ["view"],
            "additionalProperties": false,
        }),
    }
}

/// Whether `call` is the core's `ui.show`.
pub(crate) fn is_ui_show(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN && call.tool == UI_SHOW
}

/// The view a `ui.show` call asks for.
///
/// # Errors
///
/// The parse error when the arguments name no view the model may open,
/// carry an unknown field, or give a page to a view other than the
/// settings.
pub(crate) fn view(call: &ToolCall) -> Result<HudView, serde_json::Error> {
    let Args { view, page } = Args::deserialize(&call.arguments)?;
    match (view, page) {
        (View::Settings, page) => Ok(HudView::Settings { page }),
        (_, Some(_)) => Err(serde_json::Error::custom("only the settings have pages")),
        (View::Orb, None) => Ok(HudView::Orb),
        (View::Fullscreen, None) => Ok(HudView::Fullscreen),
        (View::History, None) => Ok(HudView::History),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jarvis_protocol::{PluginId, ToolCallId};
    use serde_json::Value;

    fn call(arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("t1.1"),
            plugin_id: PluginId::new(CORE_PLUGIN),
            tool: UI_SHOW.to_owned(),
            arguments,
            decision: None,
            summary: None,
        }
    }

    #[test]
    fn reads_the_views() {
        assert_eq!(
            view(&call(json!({ "view": "fullscreen" }))).unwrap(),
            HudView::Fullscreen
        );
        assert_eq!(
            view(&call(json!({ "view": "settings", "page": "model" }))).unwrap(),
            HudView::Settings {
                page: Some("model".into())
            }
        );
        assert!(is_ui_show(&call(json!({}))));
    }

    #[test]
    fn refuses_an_unknown_view_or_field() {
        assert!(view(&call(json!({ "view": "kitchen" }))).is_err());
        assert!(view(&call(json!({}))).is_err());
        // A widget belongs to its plugin: the model does not open one.
        assert!(
            view(&call(
                json!({ "view": "widget", "pluginId": "a", "widgetId": "b" })
            ))
            .is_err()
        );
        let err = view(&call(json!({ "view": "orb", "size": 2 }))).unwrap_err();
        assert!(err.to_string().contains("unknown field `size`"), "{err}");
        let err = view(&call(json!({ "view": "fullscreen", "page": "x" }))).unwrap_err();
        assert!(err.to_string().contains("only the settings"), "{err}");
    }

    #[test]
    fn another_plugins_tool_is_not_ui_show() {
        let mut other = call(json!({}));
        other.plugin_id = PluginId::new("jarvis.files");
        assert!(!is_ui_show(&other));
    }
}
