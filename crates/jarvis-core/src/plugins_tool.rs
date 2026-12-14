//! The core tools on plugins. `plugins.enable`: « réactive le plugin Mail »
//! runs the same command as the settings' button, with no card unless the
//! turn read text from outside (ADR-0030) or the user set it to « Demander ».
//! `plugins.list`: « quels plugins as-tu ? » reads what `plugin.list` gives,
//! each plugin with its state and what its tools do, and changes nothing.
//!
//! A leaf: the agent loop, the permission gate and the orchestrator name it;
//! the plugin host answers it.

use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use jarvis_protocol::{CORE_PLUGIN, CoreToolName, PluginInfo, PluginState, ToolCall, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};
use tracing::Instrument;

/// Name of the core tool that turns a plugin on.
pub(crate) const PLUGINS_ENABLE: &str = CoreToolName::PluginsEnable.as_str();

/// Name of the core tool that lists the plugins.
pub(crate) const PLUGINS_LIST: &str = CoreToolName::PluginsList.as_str();

/// The arguments of `plugins.list`: none, and no unknown field.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListArgs {}

/// The arguments of `plugins.enable`, parsed strictly: the model's output is
/// untrusted (ADR-0007).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnableArgs {
    /// The plugin's name or id.
    plugin: String,
}

/// The tool as the model sees it.
pub(crate) fn spec() -> ToolSpec {
    ToolSpec {
        name: PLUGINS_ENABLE.to_owned(),
        description:
            "Restart a plugin Jarvis gave up on after it failed, only when the user asks for it."
                .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "plugin": { "type": "string", "description": "The plugin's name, as the user says it." },
            },
            "required": ["plugin"],
            "additionalProperties": false,
        }),
    }
}

/// The listing tool as the model sees it.
pub(crate) fn list_spec() -> ToolSpec {
    ToolSpec {
        name: PLUGINS_LIST.to_owned(),
        description: "List the plugins installed in Jarvis: whether each is on, and what its \
                      tools do. Changes nothing."
            .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {},
            "additionalProperties": false,
        }),
    }
}

/// Whether `call` is the core's `plugins.enable`.
pub(crate) fn is_enable(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN && call.tool == PLUGINS_ENABLE
}

/// Whether `call` is the core's `plugins.list`.
pub(crate) fn is_list(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN && call.tool == PLUGINS_LIST
}

/// Whether the arguments of `call` can be read.
///
/// # Errors
///
/// A reason the model can read: no plugin named, or an unknown field.
pub(crate) fn check(call: &ToolCall) -> Result<(), String> {
    if is_list(call) {
        return ListArgs::deserialize(&call.arguments)
            .map(drop)
            .map_err(|err| format!("plugins.list takes no argument: {err}"));
    }
    if !is_enable(call) {
        return Ok(());
    }
    named(&call.arguments).map(drop)
}

/// The plugin `plugins.enable` with `arguments` names.
fn named(arguments: &Value) -> Result<String, String> {
    let EnableArgs { plugin } = EnableArgs::deserialize(arguments)
        .map_err(|err| format!("plugins.enable takes a plugin's name: {err}"))?;
    let plugin = plugin.trim();
    if plugin.is_empty() {
        return Err("plugins.enable needs a plugin's name".to_owned());
    }
    Ok(plugin.to_owned())
}

/// Turns plugins on for the user's voice, and lists them: the plugin host.
#[async_trait]
pub(crate) trait PluginControl: Send + Sync {
    /// Whether this build has any plugin.
    fn has_plugins(&self) -> bool;

    /// Every plugin with its state, as `plugin.list` gives them.
    fn plugins(&self) -> Vec<PluginInfo>;

    /// The names of every plugin's tools, as their manifests declare them.
    fn tool_names(&self) -> Arc<[String]>;

    /// Turns the plugin `named` on; says what the model may tell, or why not.
    async fn enable_named(self: Arc<Self>, named: String) -> Result<String, String>;

    /// Whether a plugin's notice asks to restart it.
    fn offers_relaunch(&self) -> bool;

    /// Turns that plugin on again.
    async fn relaunch(self: Arc<Self>);
}

/// Gives the agent loop and the orchestrator the plugin host, made after
/// them. Weak, so neither keeps the other alive.
#[derive(Clone, Default)]
pub struct PluginLink(Arc<OnceLock<Weak<dyn PluginControl>>>);

impl std::fmt::Debug for PluginLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginLink")
            .field("offered", &self.offers_tool())
            .finish()
    }
}

impl PluginLink {
    /// Binds the link, once: a second binding is ignored.
    pub(crate) fn bind(&self, control: Weak<dyn PluginControl>) {
        if self.0.set(control).is_err() {
            tracing::warn!("plugins.enable is already answered");
        }
    }

    fn control(&self) -> Option<Arc<dyn PluginControl>> {
        self.0.get().and_then(Weak::upgrade)
    }

    /// Whether the model is offered the tool: something answers it, and
    /// there is a plugin to turn on.
    pub(crate) fn offers_tool(&self) -> bool {
        self.control().is_some_and(|control| control.has_plugins())
    }

    /// The names of the plugins' tools; none while nothing answers.
    pub(crate) fn tool_names(&self) -> Arc<[String]> {
        self.control()
            .map_or_else(|| Arc::from([]), |control| control.tool_names())
    }

    /// Whether a plugin waits for « oui, relance-le ».
    pub(crate) fn offers_relaunch(&self) -> bool {
        self.control()
            .is_some_and(|control| control.offers_relaunch())
    }

    /// Turns on again the plugin that waits, if one still does.
    pub(crate) async fn relaunch(self) {
        if let Some(control) = self.control() {
            control.relaunch().await;
        }
    }
}

/// Runs an allowed `plugins.enable` through `link`, in a task of its own: a
/// turn cancelled meanwhile never leaves a plugin half turned on.
///
/// # Errors
///
/// A reason the model can read: no such plugin, or nothing answers the tool.
pub(crate) async fn run(link: &PluginLink, call: &ToolCall) -> Result<String, String> {
    let plugin = named(&call.arguments)?;
    let control = link.control().ok_or("the plugins cannot be reached")?;
    tokio::spawn(control.enable_named(plugin).in_current_span())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "enabling a plugin stopped");
            "the plugin could not be turned on".to_owned()
        })?
}

/// Answers `plugins.list` through `link`: one line per plugin.
///
/// # Errors
///
/// A reason the model can read, when nothing answers the tool.
pub(crate) fn list(link: &PluginLink) -> Result<String, String> {
    let control = link.control().ok_or("the plugins cannot be reached")?;
    Ok(describe(&control.plugins()))
}

/// The plugins as the model reads them: each one's name, state, what it is
/// for and what its tools do, by their labels.
fn describe(plugins: &[PluginInfo]) -> String {
    if plugins.is_empty() {
        return "No plugin is installed.".to_owned();
    }
    let mut text = String::new();
    for info in plugins {
        let meta = &info.manifest.plugin;
        let state = match &info.state {
            PluginState::Running => "on",
            PluginState::Starting => "starting",
            PluginState::Restarting { .. } => "restarting after a failure",
            PluginState::Failed { .. } => "stopped after failing; it can be restarted",
            PluginState::Disabled => "off; only the user turns it on, in the settings",
        };
        text.extend(["- ", meta.name.as_str(), " (", state, ")"]);
        let description = meta.description.trim().trim_end_matches('.');
        if !description.is_empty() {
            text.extend([": ", description]);
        }
        let tools: Vec<&str> = info
            .manifest
            .engine
            .iter()
            .flat_map(|engine| &engine.tools)
            .map(|tool| {
                tool.label
                    .as_ref()
                    .map_or(tool.name.as_str(), |label| label.en.as_str())
            })
            .collect();
        if !tools.is_empty() {
            text.extend([". Its tools: ", tools.join(", ").as_str()]);
        }
        text.push_str(".\n");
    }
    text
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PluginId, ToolCallId};

    use super::*;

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
    fn reads_one_plugin_name_and_nothing_else() {
        assert_eq!(check(&call(json!({ "plugin": "Mail" }))), Ok(()));
        for arguments in [
            json!({}),
            json!({ "plugin": "  " }),
            json!({ "plugin": 3 }),
            json!({ "plugin": "Mail", "force": true }),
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
        for arguments in [json!({ "plugin": "Mail" }), json!("all"), json!(null)] {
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
                        "readOnly": true,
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
            "- Mail (on): Reads the mail. Its tools: Search the mails, mail.sort.\n\
             - Files (off; only the user turns it on, in the settings): Reads the files.\n\
             - Notes (stopped after failing; it can be restarted): Reads the notes.\n"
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
}
