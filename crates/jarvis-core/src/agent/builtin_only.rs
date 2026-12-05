//! The loop's tools and gate while only the core's own tools exist: no
//! plugin host yet (JAR-7), no permission gate yet (JAR-8). Jarvis runs a
//! text turn with them (JAR-62); they say what is missing, and never stand
//! in for a missing plugin or user's answer.

use async_trait::async_trait;
use jarvis_protocol::{
    CORE_PLUGIN, EngineError, PluginEngineSpec, PluginId, PluginNoticeMessage, ToolCall,
    ToolResult, TurnId,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::calls::error_result;
use super::ports::{PlanGate, RegisteredTool, Reviewed, ToolExecutor, Verdict};

/// Why a plugin's call is refused, as the model reads it.
const NO_PLUGINS: &str = "plugins are not available in this version of Jarvis";

/// A [`ToolExecutor`] with no plugin: it offers no tool and refuses to
/// enable one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct NoPlugins;

#[async_trait]
impl ToolExecutor for NoPlugins {
    async fn tools(&self) -> Vec<RegisteredTool> {
        Vec::new()
    }

    async fn call(
        &self,
        _turn_id: &TurnId,
        call: &ToolCall,
        _cancel: CancellationToken,
    ) -> ToolResult {
        // The loop only calls tools listed by `tools`, and the core's own run
        // in the loop: this is reached only if that changes.
        error_result(&call.id, NO_PLUGINS)
    }

    async fn register(&self, plugin: &PluginEngineSpec) -> Result<(), EngineError> {
        Err(EngineError::Mcp {
            plugin_id: plugin.plugin_id.clone(),
            name: plugin
                .servers
                .first()
                .map(|server| server.name.clone())
                .unwrap_or_default(),
            reason: NO_PLUGINS.to_owned(),
        })
    }

    async fn unregister(&self, _plugin_id: &PluginId) {}

    fn take_notices(&self) -> Option<mpsc::UnboundedReceiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

/// A [`PlanGate`] that allows the core's own tools (`ui.show` opens a view,
/// `load_skill` reads a skill: neither touches the user's files or the
/// system) and refuses every other call. It asks the user nothing: the
/// permission gate (JAR-8) replaces it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CoreToolsOnly;

#[async_trait]
impl PlanGate for CoreToolsOnly {
    async fn review(
        &self,
        _turn_id: &TurnId,
        calls: Vec<ToolCall>,
        _cancel: &CancellationToken,
    ) -> Vec<Reviewed> {
        calls
            .into_iter()
            .map(|call| {
                let verdict = if call.plugin_id.as_str() == CORE_PLUGIN {
                    Verdict::Allow
                } else {
                    Verdict::Refuse {
                        reason: NO_PLUGINS.to_owned(),
                    }
                };
                Reviewed { call, verdict }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{McpServerSpec, ToolCallId};
    use serde_json::json;

    use super::*;

    fn call(plugin: &str, tool: &str) -> ToolCall {
        ToolCall {
            id: ToolCallId::new(format!("{plugin}/{tool}")),
            plugin_id: PluginId::new(plugin),
            tool: tool.to_owned(),
            arguments: json!({}),
            decision: None,
            summary: None,
        }
    }

    #[tokio::test]
    async fn allows_the_core_tools_and_refuses_the_others() {
        let calls = vec![
            call(CORE_PLUGIN, "ui.show"),
            call("jarvis.files", "files.delete"),
            call(CORE_PLUGIN, "load_skill"),
        ];
        let reviewed = CoreToolsOnly
            .review(&TurnId::new("t"), calls.clone(), &CancellationToken::new())
            .await;
        let verdicts: Vec<_> = reviewed.iter().map(|r| r.verdict.clone()).collect();
        assert_eq!(
            verdicts,
            [
                Verdict::Allow,
                Verdict::Refuse {
                    reason: NO_PLUGINS.to_owned()
                },
                Verdict::Allow,
            ]
        );
        // The calls come back unchanged, in order.
        let back: Vec<_> = reviewed.into_iter().map(|r| r.call).collect();
        assert_eq!(back, calls);
    }

    #[tokio::test]
    async fn has_no_tool_and_enables_no_plugin() {
        assert_eq!(NoPlugins.tools().await, Vec::<RegisteredTool>::new());
        assert!(NoPlugins.take_notices().is_none());
        let result = NoPlugins
            .call(
                &TurnId::new("t"),
                &call("jarvis.files", "files.read"),
                CancellationToken::new(),
            )
            .await;
        assert!(result.is_error);
        let spec = PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.files"),
            servers: vec![McpServerSpec {
                name: "files".to_owned(),
                command: "jarvis-files".to_owned(),
                args: Vec::new(),
                env: Vec::new(),
            }],
            skills: Vec::new(),
            tools: Vec::new(),
        };
        let err = NoPlugins.register(&spec).await.unwrap_err();
        assert!(
            matches!(&err, EngineError::Mcp { plugin_id, name, .. } if plugin_id.as_str() == "jarvis.files" && name == "files"),
            "{err}"
        );
    }
}
