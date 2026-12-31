use jarvis_protocol::{PluginId, ToolCallId};

use super::{
    Arc, CORE_PLUGIN, HashMap, Lang, OffPlugin, PLUGINS_ENABLE, PLUGINS_LIST, PluginControl,
    PluginInfo, PluginLink, PluginState, SpokenTool, ToolCall, Value, async_trait, check, describe,
    is_enable, is_id, is_list, json,
};

fn call(arguments: Value) -> ToolCall {
    named_call(PLUGINS_ENABLE, arguments)
}

fn named_call(tool: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(CORE_PLUGIN),
        tool: tool.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

#[test]
fn reads_one_plugin_id_and_nothing_else() {
    assert_eq!(check(&call(json!({ "plugin": "jarvis.mail" }))), Ok(()));
    for arguments in [
        json!({}),
        json!({ "plugin": "  " }),
        json!({ "plugin": 3 }),
        json!({ "plugin": "jarvis.mail", "force": true }),
    ] {
        assert!(check(&call(arguments.clone())).is_err(), "{arguments}");
    }
}

#[test]
fn another_plugins_tool_of_the_same_name_is_not_the_cores() {
    let mut other = call(json!({}));
    other.plugin_id = PluginId::new("jarvis.mail");
    assert!(!is_enable(&other));
    assert_eq!(check(&other), Ok(()));
}

#[test]
fn listing_the_plugins_takes_no_argument() {
    assert_eq!(check(&named_call(PLUGINS_LIST, json!({}))), Ok(()));
    for arguments in [
        json!({ "plugin": "jarvis.mail" }),
        json!("all"),
        json!(null),
    ] {
        assert!(
            check(&named_call(PLUGINS_LIST, arguments.clone())).is_err(),
            "{arguments}"
        );
    }
    assert!(is_list(&named_call(PLUGINS_LIST, json!({}))));
    assert!(!is_enable(&named_call(PLUGINS_LIST, json!({}))));
}

fn plugin(name: &str, state: PluginState, engine: Option<Value>) -> PluginInfo {
    let id = name.to_lowercase();
    let mut manifest = json!({
        "plugin": {
            "id": format!("jarvis.{id}"),
            "name": name,
            "description": format!("Reads the {id}."),
            "version": "1.0.0",
            "api": jarvis_protocol::PLUGIN_API,
        },
    });
    if let Some(engine) = engine {
        manifest["engine"] = engine;
    }
    PluginInfo {
        manifest: serde_json::from_value(manifest).expect("a manifest"),
        state,
        icon_svg: None,
    }
}

#[test]
fn the_list_gives_each_plugin_its_state_and_its_tools_by_label() {
    let mail = plugin(
        "Mail",
        PluginState::Running,
        Some(json!({
            "tools": [
                {
                    "name": "mail.search",
                    "effect": {
                        "changes": false,
                        "reversible": true,
                        "leaves": false,
                        "ask": "never",
                    },
                    "label": { "en": "Search the mails", "fr": "Chercher des mails" },
                },
                { "name": "mail.sort" },
            ],
        })),
    );
    let files = plugin("Files", PluginState::Disabled, None);
    let failed = plugin(
        "Notes",
        PluginState::Failed {
            reason: "the notes server crashed".to_owned(),
        },
        None,
    );
    let text = describe(&[mail, files, failed]);
    assert_eq!(
        text,
        "- Mail (jarvis.mail, on): Reads the mail. Its tools: Search the mails, mail.sort.\n\
         - Files (jarvis.files, off; plugins.enable asks the user to turn it on): Reads the files.\n\
         - Notes (jarvis.notes, stopped after failing; it can be restarted): Reads the notes.\n"
    );
    assert!(
        !text.contains("crashed"),
        "a failure's reason stays in the log"
    );
}

#[test]
fn an_empty_build_says_it_has_no_plugin() {
    assert_eq!(describe(&[]), "No plugin is installed.");
}

/// A host that holds `plugins` and turns none on.
struct Plugins(Vec<PluginInfo>);

#[async_trait]
impl PluginControl for Plugins {
    fn has_plugins(&self) -> bool {
        !self.0.is_empty()
    }

    fn plugins(&self) -> Vec<PluginInfo> {
        self.0.clone()
    }

    fn spoken_tools(&self) -> Arc<[SpokenTool]> {
        Arc::from([])
    }

    async fn enable_named(
        self: Arc<Self>,
        named: String,
        _confirmed: bool,
    ) -> Result<String, String> {
        Err(named)
    }

    fn offers_relaunch(&self) -> bool {
        false
    }

    async fn relaunch(self: Arc<Self>) {}
}

/// A link bound to a host of `plugins`, and the host that keeps it alive.
fn linked(plugins: Vec<PluginInfo>) -> (PluginLink, Arc<dyn PluginControl>) {
    let control: Arc<dyn PluginControl> = Arc::new(Plugins(plugins));
    let link = PluginLink::default();
    link.bind(Arc::downgrade(&control));
    (link, control)
}

fn mail_files_notes() -> Vec<PluginInfo> {
    vec![
        plugin("Mail", PluginState::Running, None),
        plugin("Files", PluginState::Disabled, None),
        plugin("Agenda", PluginState::NeedsSettings, None),
        plugin(
            "Notes",
            PluginState::Failed {
                reason: "crashed".to_owned(),
            },
            None,
        ),
    ]
}

#[test]
fn the_plugins_off_are_those_left_off_and_those_given_up() {
    let (link, _control) = linked(mail_files_notes());
    assert_eq!(
        link.off(),
        [
            OffPlugin {
                id: "jarvis.files".to_owned(),
                description: "Reads the files.".to_owned(),
            },
            OffPlugin {
                id: "jarvis.agenda".to_owned(),
                description: "Reads the agenda.".to_owned(),
            },
            OffPlugin {
                id: "jarvis.notes".to_owned(),
                description: "Reads the notes.".to_owned(),
            },
        ]
    );
    assert_eq!(PluginLink::default().off(), [], "nothing answers");
}

#[test]
fn only_turning_on_a_plugin_left_off_is_marked_for_a_card() {
    let (link, _control) = linked(mail_files_notes());
    let mut list = named_call(PLUGINS_LIST, json!({}));
    list.id = ToolCallId::new("c0");
    let mut plan = vec![list];
    for (id, said) in [
        ("c1", "jarvis.files"),
        ("c2", "jarvis.notes"),
        ("c3", "jarvis.mail"),
        ("c4", "JARVIS.FILES"),
    ] {
        let mut enable = call(json!({ "plugin": said }));
        enable.id = ToolCallId::new(id);
        plan.push(enable);
    }
    let mut other = named_call(PLUGINS_ENABLE, json!({ "plugin": "jarvis.files" }));
    other.id = ToolCallId::new("c5");
    other.plugin_id = PluginId::new("jarvis.other");
    plan.push(other);

    assert_eq!(
        link.left_off(&plan, Lang::En),
        HashMap::from([
            (ToolCallId::new("c1"), "Files".to_owned()),
            (ToolCallId::new("c4"), "Files".to_owned()),
        ])
    );
    assert_eq!(
        PluginLink::default().left_off(&plan, Lang::En),
        HashMap::new()
    );
    assert_eq!(
        link.still_on(&plan, Lang::En),
        HashMap::from([
            (ToolCallId::new("c2"), "Notes".to_owned()),
            (ToolCallId::new("c3"), "Mail".to_owned()),
        ]),
        "a restart is named on its receipt, without a card"
    );
}

#[test]
fn a_plugin_is_its_id_whatever_the_case() {
    let files = plugin("Files", PluginState::Disabled, None).manifest;
    for said in ["jarvis.files", "JARVIS.FILES", " Jarvis.Files "] {
        assert!(is_id(&files, said), "{said}");
    }
    for said in ["files", "Files", "file", "jarvis", "mail"] {
        assert!(!is_id(&files, said), "{said}");
    }
}
