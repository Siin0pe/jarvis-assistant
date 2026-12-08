//! The loop's tools while only the core's own tools exist: no plugin host
//! yet (JAR-7). Jarvis runs a text turn with it (JAR-62); it says what is
//! missing, and never stands in for a missing plugin.

use async_trait::async_trait;
use jarvis_protocol::{
    EngineError, PluginEngineSpec, PluginId, PluginNoticeMessage, ToolCall, ToolResult, TurnId,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::calls::error_result;
use super::ports::{RegisteredTool, ToolExecutor};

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

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{McpServerSpec, ToolCallId, ToolOutcome};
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
        assert_eq!(result.outcome, ToolOutcome::Failed);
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
