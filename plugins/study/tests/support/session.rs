//! A real `jarvis-study` child process over stdio, for the integration tests.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use std::time::Duration;

use jarvis_plugins::StdioLauncher;
use jarvis_protocol::{
    McpLauncher, McpServerSpec, McpSession, PluginId, ToolCall, ToolCallId, ToolContent,
    ToolResult, TurnId,
};
use serde_json::Value;
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

/// Long enough for a loaded runner, far below the test's 30 s limit.
const WAIT: Duration = Duration::from_secs(10);

/// The plugin's server, as the core starts it.
pub(crate) async fn start() -> Box<dyn McpSession> {
    let (sender, _notices) = mpsc::channel(8);
    let server = McpServerSpec {
        name: "study".to_owned(),
        command: env!("CARGO_BIN_EXE_jarvis-study").to_owned(),
        args: Vec::new(),
        env: Vec::new(),
    };
    timeout(
        WAIT,
        StdioLauncher.start(&PluginId::new("jarvis.study"), &server, sender),
    )
    .await
    .expect("the start took too long")
    .expect("the study server starts")
}

/// One call of one tool of the study plugin.
fn call(tool: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new(format!("call-{tool}")),
        plugin_id: PluginId::new("jarvis.study"),
        tool: tool.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

/// Runs one call of `tool` and returns what it answered.
pub(crate) async fn run(session: &dyn McpSession, tool: &str, arguments: Value) -> ToolResult {
    timeout(
        WAIT,
        session.call(
            &TurnId::new("t-34"),
            &call(tool, arguments),
            CancellationToken::new(),
        ),
    )
    .await
    .expect("the call took too long")
}

/// The first text of a tool result.
pub(crate) fn text(result: &ToolResult) -> &str {
    match result.content.first() {
        Some(ToolContent::Text { text }) => text,
        other => panic!("no text in {other:?}"),
    }
}
