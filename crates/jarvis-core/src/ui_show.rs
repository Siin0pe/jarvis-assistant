//! The core tool `ui.show`: the model opens a HUD view, for « Jarvis, plein
//! écran ». The agent loop offers it and checks its arguments; the
//! orchestrator publishes `ui.show` when it relays the allowed call. Both
//! read the tool's contract here, so neither depends on the other.

use jarvis_protocol::{CORE_PLUGIN, CoreToolName, HudScreen, HudView, ToolCall, ToolSpec};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::json;

/// Name of the core tool that opens a HUD view.
pub(crate) const UI_SHOW: &str = CoreToolName::UiShow.as_str();

/// The arguments of `ui.show`, parsed strictly: the model's output is
/// untrusted (ADR-0007). The same fields as [`spec`]'s schema.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    /// The screens the model may open: those the user opens with
    /// `hud.show`.
    view: HudScreen,
    page: Option<String>,
}

/// The tool as the model sees it.
pub(crate) fn spec() -> ToolSpec {
    ToolSpec {
        name: UI_SHOW.to_owned(),
        description: "Open a view of the HUD: the orb, full screen, the settings or the history; back closes the settings or the history and returns to the view they were opened from."
            .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "view": { "type": "string", "enum": ["orb", "fullscreen", "settings", "history", "back"] },
                "page": { "type": "string", "description": "Settings page: functions, general, model, listening, permissions, updates or privacy." },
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
    view.view(page)
        .ok_or_else(|| serde_json::Error::custom("only the settings have pages"))
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PluginId, ToolCallId};
    use proptest::prelude::*;
    use proptest::sample::select;
    use serde_json::{Map, Value};

    use super::*;

    fn call(arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("t1.1"),
            plugin_id: PluginId::new(CORE_PLUGIN),
            tool: UI_SHOW.to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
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
        assert_eq!(
            view(&call(json!({ "view": "back" }))).unwrap(),
            HudView::Back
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

    /// A value the model could put in a field: the right kind or not.
    fn field_value() -> impl Strategy<Value = Value> {
        prop_oneof![
            select(vec![
                "orb",
                "fullscreen",
                "settings",
                "history",
                "back",
                "widget",
                "Orb",
                ""
            ])
            .prop_map(Value::from),
            any::<String>().prop_map(Value::from),
            Just(Value::Null),
            any::<i64>().prop_map(Value::from),
            any::<bool>().prop_map(Value::from),
            Just(json!({ "view": "orb" })),
            Just(json!(["settings"])),
        ]
    }

    /// Arguments the model could send: an object with known and unknown
    /// fields, or not an object at all.
    fn arguments() -> impl Strategy<Value = Value> {
        let key = select(vec!["view", "page", "pluginId", "widgetId", "type", "View"]);
        prop_oneof![
            4 => prop::collection::btree_map(key, field_value(), 0..4).prop_map(|fields| {
                Value::Object(
                    fields
                        .into_iter()
                        .map(|(key, value)| (key.to_owned(), value))
                        .collect(),
                )
            }),
            1 => field_value(),
        ]
    }

    /// What `view` must answer, written from the tool's schema.
    fn expected(arguments: &Value) -> Option<HudView> {
        let fields: &Map<String, Value> = arguments.as_object()?;
        if fields.keys().any(|key| key != "view" && key != "page") {
            return None;
        }
        let page = match fields.get("page") {
            None | Some(Value::Null) => None,
            Some(Value::String(page)) => Some(page.clone()),
            Some(_) => return None,
        };
        match (fields.get("view")?.as_str()?, page) {
            ("settings", page) => Some(HudView::Settings { page }),
            ("orb", None) => Some(HudView::Orb),
            ("fullscreen", None) => Some(HudView::Fullscreen),
            ("history", None) => Some(HudView::History),
            ("back", None) => Some(HudView::Back),
            _ => None,
        }
    }

    proptest! {
        #[test]
        fn opens_only_what_the_schema_allows(arguments in arguments()) {
            let read = view(&call(arguments.clone())).ok();
            prop_assert_eq!(read, expected(&arguments), "{}", arguments);
        }
    }
}
