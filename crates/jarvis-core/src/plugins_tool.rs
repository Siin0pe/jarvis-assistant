//! The core tools on plugins. `plugins.enable` runs the same command as the
//! settings' button. « réactive le plugin Mail » restarts a plugin given up
//! with no card unless the turn read text from outside (ADR-0030) or the
//! user set it to « Demander »; a plugin the user left off turns on only
//! after the user's « oui » on a card, whatever the tool's permission
//! (ADR-0099). `plugins.list`: « quels plugins as-tu ? » reads what
//! `plugin.list` gives, each plugin with its state and what its tools do,
//! and changes nothing. The system prompt names the plugins that are off, so
//! the model offers one instead of saying it cannot.
//!
//! A leaf: the agent loop, the permission gate and the orchestrator name it;
//! the plugin host answers it.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use jarvis_protocol::{
    CORE_PLUGIN, CoreToolName, Decision, Lang, PluginInfo, PluginManifest, PluginState, ToolCall,
    ToolCallId, ToolLabel, ToolSpec,
};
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
        description: "Turn on a plugin that is off, or restart one that failed. Call it when \
                      the user asks for it, or when a request needs a plugin that is off: the \
                      user confirms on a card."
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

/// A plugin's tool as the voice speaks of it: its name, which the voice
/// never says, and its label, said in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SpokenTool {
    /// The name the model calls it by, `writing.replace_selection`.
    pub(crate) name: String,
    /// What the user reads of it, « Remplacer le texte sélectionné »; a
    /// tool that declares none is never named aloud.
    pub(crate) label: Option<ToolLabel>,
}

/// Turns plugins on for the user's voice, and lists them: the plugin host.
#[async_trait]
pub(crate) trait PluginControl: Send + Sync {
    /// Whether this build has any plugin.
    fn has_plugins(&self) -> bool;

    /// Every plugin with its state, as `plugin.list` gives them.
    fn plugins(&self) -> Vec<PluginInfo>;

    /// Every plugin's tools, as their manifests declare them.
    fn spoken_tools(&self) -> Arc<[SpokenTool]>;

    /// Turns the plugin `named` on; says what the model may tell, or why not.
    /// A plugin the user left off turns on only when `confirmed`: the user
    /// said « oui » on the step's card.
    async fn enable_named(
        self: Arc<Self>,
        named: String,
        confirmed: bool,
    ) -> Result<String, String>;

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

    /// The plugins' tools; none while nothing answers.
    pub(crate) fn spoken_tools(&self) -> Arc<[SpokenTool]> {
        self.control()
            .map_or_else(|| Arc::from([]), |control| control.spoken_tools())
    }

    /// The plugins that give no tool: off by the user's choice, given up
    /// after failing, or with a required setting still empty, as the system
    /// prompt lists them; none while nothing answers.
    pub(crate) fn off(&self) -> Vec<OffPlugin> {
        self.control().map_or_else(Vec::new, |control| {
            control
                .plugins()
                .iter()
                .filter(|info| {
                    matches!(
                        info.state,
                        PluginState::Disabled
                            | PluginState::NeedsSettings
                            | PluginState::Failed { .. }
                    )
                })
                .map(|info| OffPlugin {
                    name: info.manifest.plugin.name.get(Lang::En).to_owned(),
                    description: info.manifest.plugin.description.get(Lang::En).to_owned(),
                })
                .collect()
        })
    }

    /// For each `plugins.enable` of `plan` that names a plugin the user left
    /// off, that plugin's name: the gate asks a card for it.
    pub(crate) fn left_off(&self, plan: &[ToolCall], lang: Lang) -> HashMap<ToolCallId, String> {
        self.enabled_names(plan, lang, |state| *state == PluginState::Disabled)
    }

    /// For each `plugins.enable` of `plan` that names any other plugin, that
    /// plugin's name, for its receipt: no card is asked for it.
    pub(crate) fn still_on(&self, plan: &[ToolCall], lang: Lang) -> HashMap<ToolCallId, String> {
        self.enabled_names(plan, lang, |state| *state != PluginState::Disabled)
    }

    /// The name, in `lang`, of the plugin each `plugins.enable` of `plan`
    /// names, among those whose state `keep` accepts.
    fn enabled_names(
        &self,
        plan: &[ToolCall],
        lang: Lang,
        keep: fn(&PluginState) -> bool,
    ) -> HashMap<ToolCallId, String> {
        let enables: Vec<(&ToolCall, String)> = plan
            .iter()
            .filter(|call| is_enable(call))
            .filter_map(|call| named(&call.arguments).ok().map(|said| (call, said)))
            .collect();
        if enables.is_empty() {
            return HashMap::new();
        }
        let Some(control) = self.control() else {
            return HashMap::new();
        };
        let plugins = control.plugins();
        enables
            .into_iter()
            .filter_map(|(call, said)| {
                plugins
                    .iter()
                    .find(|info| is_named(&info.manifest, &said))
                    .filter(|info| keep(&info.state))
                    .map(|info| {
                        let name = info.manifest.plugin.name.get(lang).to_owned();
                        (call.id.clone(), name)
                    })
            })
            .collect()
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

/// A plugin that is off, as the system prompt names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OffPlugin {
    /// Its name, as the settings show it.
    pub(crate) name: String,
    /// What it does, in one line.
    pub(crate) description: String,
}

/// Whether the plugin of `manifest` is the one `said` names: its name in any
/// language or its id, with or without `jarvis.`, whatever the case.
pub(crate) fn is_named(manifest: &PluginManifest, said: &str) -> bool {
    let wanted = said.trim().to_lowercase();
    let id = manifest.plugin.id.as_str().to_lowercase();
    id == wanted
        || id.strip_prefix("jarvis.") == Some(wanted.as_str())
        || manifest
            .plugin
            .name
            .values()
            .any(|name| name.to_lowercase() == wanted)
}

/// Runs an allowed `plugins.enable` through `link`, in a task of its own: a
/// turn cancelled meanwhile never leaves a plugin half turned on. The call
/// is confirmed when the gate asked it on a card and the user allowed it.
///
/// # Errors
///
/// A reason the model can read: no such plugin, a plugin left off with no
/// « oui », or nothing answers the tool.
pub(crate) async fn run(link: &PluginLink, call: &ToolCall) -> Result<String, String> {
    let plugin = named(&call.arguments)?;
    let confirmed = call.decision == Some(Decision::Ask);
    let control = link.control().ok_or("the plugins cannot be reached")?;
    tokio::spawn(control.enable_named(plugin, confirmed).in_current_span())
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
            PluginState::NeedsSettings => {
                "on, but it gives no tool until the user fills in its settings in Fonctions"
            }
            PluginState::Starting => "starting",
            PluginState::Restarting { .. } => "restarting after a failure",
            PluginState::Failed { .. } => "stopped after failing; it can be restarted",
            PluginState::Disabled => "off; plugins.enable asks the user to turn it on",
        };
        text.extend(["- ", meta.name.get(Lang::En), " (", state, ")"]);
        let description = meta.description.get(Lang::En).trim().trim_end_matches('.');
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
                    .map_or(tool.name.as_str(), |label| label.get(Lang::En))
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
mod tests;
