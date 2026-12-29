//! The core tool `ui.show`: the model opens a HUD view, for
//! « agrandis-toi ». The agent loop offers it and checks its arguments; the
//! orchestrator publishes `ui.show` when it relays the allowed call. Both
//! read the tool's contract here, so neither depends on the other.

use jarvis_protocol::{
    CORE_PLUGIN, CoreToolName, DisplayMode, HudScreen, HudView, ToolCall, ToolSpec,
};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::json;

/// Name of the core tool that opens a HUD view.
pub(crate) const UI_SHOW: &str = CoreToolName::UiShow.as_str();

/// The page the HUD opens when none, or one it does not know, is asked for.
const MODEL_PAGE: (&str, &str) = (
    "model",
    "the model and the voice: the model used, Jarvis's voice and a test of it, the answers \
     read aloud or not, the microphone, and waking Jarvis by saying its name",
);

/// The settings pages, in the HUD's order (`SETTINGS_SECTIONS` of
/// `nav/screen.ts`), each with what the user sets there: the result of
/// `ui.show` gives it to the model, so it can tell the user what the page
/// changes and go on with the rest of the request.
const PAGES: [(&str, &str); 7] = [
    (
        "functions",
        "the plugins: each one turned on or off, its settings, what its tools may do and the \
         rules saved from the permission cards",
    ),
    (
        "general",
        "the light theme, where the function bar sits, starting with the computer, and the \
         first-launch journey again",
    ),
    (
        "display",
        "how the window takes the screen (full screen, borderless or windowed), the screen it \
         opens on and its resolution",
    ),
    MODEL_PAGE,
    (
        "listening",
        "the listening and the memory: the keys of the listening commands (Jarvis, pause, \
         stop), how long before Jarvis rests with no exchange, remembering the requests or \
         not, and the memories to forget",
    ),
    (
        "updates",
        "the version running, checking for updates by hand or automatically, and installing one",
    ),
    (
        "privacy",
        "where to erase the memories and the conversations, the folders of Jarvis's data and \
         logs, the forbidden and protected folders, and the switch that lets Jarvis delete a \
         folder that is not empty",
    ),
];

/// The page the HUD opens for `page`: its own, or the model page for none or
/// one it does not know.
fn page(page: Option<&str>) -> (&'static str, &'static str) {
    page.and_then(|asked| PAGES.iter().copied().find(|(name, _)| *name == asked))
        .unwrap_or(MODEL_PAGE)
}

/// The arguments of `ui.show`, parsed strictly: the model's output is
/// untrusted (ADR-0007). The same fields as [`spec`]'s schema.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    view: String,
    page: Option<String>,
}

/// The views the model may open, by the names it reads: the screens the user
/// opens with `hud.show`. [`HudScreen::Fullscreen`] is `large`: it fills the
/// screen in one display mode only, and under its own name the model says it
/// is in full screen when the window is not.
const VIEWS: [(&str, HudScreen); 5] = [
    ("orb", HudScreen::Orb),
    (LARGE, HudScreen::Fullscreen),
    ("settings", HudScreen::Settings),
    ("history", HudScreen::History),
    ("back", HudScreen::Back),
];

const LARGE: &str = "large";

/// The tool as the model sees it.
pub(crate) fn spec() -> ToolSpec {
    ToolSpec {
        name: UI_SHOW.to_owned(),
        description: "Open a view of your own window: the orb (small and round, a bubble: it closes the large window), large (\"agrandis-toi\"), the settings or the history; back closes the settings or the history and returns to the view they were opened from. To take the whole screen, use settings.set displayMode instead. Its result says what the opened settings page holds."
            .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "view": { "type": "string", "enum": VIEWS.map(|(name, _)| name) },
                "page": {
                    "type": "string",
                    "enum": PAGES.map(|(name, _)| name),
                    "description": "Settings page: the voice and the microphone are on model, the memory on listening, the plugins on functions.",
                },
            },
            "required": ["view"],
            "additionalProperties": false,
        }),
    }
}

/// What the model reads once `view` is open: for the settings, the page
/// opened and what the user sets there; for the large view, the `mode` the
/// window is in, so that Jarvis claims neither a full screen nor a change that
/// did not happen, and a request for full screen goes on.
pub(crate) fn result(view: &HudView, mode: Option<DisplayMode>) -> String {
    match view {
        HudView::Fullscreen => {
            let shown_as = |mode: &str| {
                format!(
                    "Shown: Jarvis's own window, in {mode} mode, not full screen. If it was \
                     already shown, nothing changed: never say it grew. If the user asked for \
                     full screen, set displayMode to \"fullscreen\" with settings.set; if only \
                     for bigger, offer it."
                )
            };
            match mode {
                Some(DisplayMode::Borderless) => shown_as("borderless"),
                Some(DisplayMode::Windowed) => shown_as("windowed"),
                Some(DisplayMode::Fullscreen) => "Shown: Jarvis's own window, in full screen. If \
                                                  it was already shown, nothing changed."
                    .to_owned(),
                None => "Shown: Jarvis's own window.".to_owned(),
            }
        }
        HudView::Settings { page: asked } => {
            let (name, holds) = page(asked.as_deref());
            format!("Shown: the settings page {name}, which holds {holds}.")
        }
        HudView::Orb | HudView::History | HudView::Back | HudView::Widget { .. } => {
            "Shown.".to_owned()
        }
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
    let screen = VIEWS
        .iter()
        .find(|(offered, _)| *offered == view.as_str())
        .map(|(_, screen)| *screen)
        .ok_or_else(|| {
            let offered = VIEWS.map(|(name, _)| name).join(", ");
            serde_json::Error::custom(format!("{view:?} is none of {offered}"))
        })?;
    screen
        .view(page)
        .ok_or_else(|| serde_json::Error::custom("only the settings have pages"))
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PluginId, ToolCallId};
    use proptest::prelude::{Just, Strategy, any, prop, prop_assert_eq, prop_oneof, proptest};
    use proptest::sample::select;
    use serde_json::{Map, Value};

    use super::{
        CORE_PLUGIN, DisplayMode, HudView, MODEL_PAGE, PAGES, ToolCall, UI_SHOW, is_ui_show, json,
        result, spec, view,
    };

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
            view(&call(json!({ "view": "large" }))).unwrap(),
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
    fn the_result_of_a_settings_page_says_what_it_holds() {
        let voice = result(
            &HudView::Settings {
                page: Some("model".into()),
            },
            None,
        );
        assert!(
            voice.starts_with("Shown: the settings page model"),
            "{voice}"
        );
        for holds in [
            "Jarvis's voice",
            "microphone",
            "read aloud",
            "saying its name",
        ] {
            assert!(voice.contains(holds), "{voice}");
        }
        let memory = result(
            &HudView::Settings {
                page: Some("listening".into()),
            },
            None,
        );
        assert!(memory.contains("memories to forget"), "{memory}");
        assert_eq!(result(&HudView::History, None), "Shown.");
    }

    #[test]
    fn a_settings_page_the_hud_does_not_know_reads_as_the_model_page() {
        let model = result(
            &HudView::Settings {
                page: Some("model".into()),
            },
            None,
        );
        for page in [None, Some("voice".to_owned())] {
            assert_eq!(result(&HudView::Settings { page }, None), model);
        }
    }

    #[test]
    fn a_window_that_is_not_full_screen_is_told_to_the_model() {
        assert_eq!(
            result(&HudView::Fullscreen, None),
            "Shown: Jarvis's own window."
        );
        assert_eq!(
            result(&HudView::Fullscreen, Some(DisplayMode::Fullscreen)),
            "Shown: Jarvis's own window, in full screen. If it was already shown, nothing changed."
        );
        for (mode, name) in [
            (DisplayMode::Borderless, "borderless"),
            (DisplayMode::Windowed, "windowed"),
        ] {
            let told = result(&HudView::Fullscreen, Some(mode));
            assert!(
                told.contains(&format!("in {name} mode, not full screen")),
                "{told}"
            );
            assert!(told.contains("never say it grew"), "{told}");
            assert!(told.contains("if only for bigger, offer it"), "{told}");
            assert!(told.contains("set displayMode to \"fullscreen\""), "{told}");
        }
    }

    #[test]
    fn the_pages_are_the_huds_settings_sections_in_its_order() {
        let screen = include_str!("../../jarvis-shell/src/lib/nav/screen.ts");
        let list = screen
            .split_once("SETTINGS_SECTIONS = [")
            .and_then(|(_, rest)| rest.split_once(']'))
            .map(|(list, _)| list)
            .expect("the HUD lists its settings sections");
        let sections: Vec<&str> = list
            .split(',')
            .map(|entry| entry.trim().trim_matches('"'))
            .filter(|entry| !entry.is_empty())
            .collect();
        let pages: Vec<&str> = PAGES.iter().map(|(name, _)| *name).collect();
        assert_eq!(pages, sections);
        assert_eq!(MODEL_PAGE.0, "model", "the HUD's DEFAULT_SECTION");
        assert!(screen.contains("DEFAULT_SECTION: SettingsSection = \"model\""));
    }

    #[test]
    fn the_description_says_the_window_is_jarvis_s_own() {
        let told = spec().description;
        assert!(told.contains("a view of your own window"), "{told}");
        assert!(
            told.contains("the orb (small and round, a bubble: it closes the large window)"),
            "{told}"
        );
    }

    #[test]
    fn no_view_is_offered_as_a_full_screen() {
        let spec = spec();
        let views = &spec.input_schema["properties"]["view"]["enum"];
        assert_eq!(
            *views,
            json!(["orb", "large", "settings", "history", "back"])
        );
        assert!(!spec.description.contains("fullscreen"));
        assert!(
            spec.description
                .contains("the whole screen, use settings.set displayMode")
        );
        assert!(spec.description.contains("large (\"agrandis-toi\")"));
        let refused = view(&call(json!({ "view": "kitchen" }))).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "\"kitchen\" is none of orb, large, settings, history, back"
        );
        let refused = view(&call(json!({ "view": "fullscreen" }))).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "\"fullscreen\" is none of orb, large, settings, history, back"
        );
        for name in views.as_array().unwrap() {
            assert!(view(&call(json!({ "view": name }))).is_ok(), "{name}");
        }
    }

    #[test]
    fn the_schema_offers_the_settings_pages() {
        let schema = spec().input_schema;
        assert_eq!(
            schema["properties"]["page"]["enum"],
            json!(PAGES.map(|(name, _)| name))
        );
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
        let err = view(&call(json!({ "view": "large", "page": "x" }))).unwrap_err();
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
                "large",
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
            ("large", None) => Some(HudView::Fullscreen),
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
