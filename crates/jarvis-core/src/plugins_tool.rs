//! The core tool `plugins.enable` (JAR-176): « réactive le plugin Mail »
//! runs the same command as the settings' button, with no card unless the
//! turn read text from outside (ADR-0030) or the validation mode asks one.
//!
//! A leaf: the agent loop, the permission gate and the orchestrator name it;
//! the plugin host answers it.

use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use jarvis_protocol::{CORE_PLUGIN, CoreToolName, ToolCall, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};
use tracing::Instrument;

/// Name of the core tool that turns a plugin on.
pub(crate) const PLUGINS_ENABLE: &str = CoreToolName::PluginsEnable.as_str();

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

/// Whether `call` is the core's `plugins.enable`.
pub(crate) fn is_enable(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN && call.tool == PLUGINS_ENABLE
}

/// Whether the arguments of `call` can be read.
///
/// # Errors
///
/// A reason the model can read: no plugin named, or an unknown field.
pub(crate) fn check(call: &ToolCall) -> Result<(), String> {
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

/// Turns plugins on for the user's voice: the plugin host.
#[async_trait]
pub(crate) trait PluginControl: Send + Sync {
    /// Whether this build has any plugin.
    fn has_plugins(&self) -> bool;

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

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PluginId, ToolCallId};

    use super::*;

    fn call(arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(CORE_PLUGIN),
            tool: PLUGINS_ENABLE.to_owned(),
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
}
