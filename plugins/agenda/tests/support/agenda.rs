//! The agenda server as the core starts it, a real child process over
//! stdio, for the test binaries that drive it.

use std::time::Duration;

use jarvis_plugins::StdioLauncher;
use jarvis_protocol::{
    McpLauncher, McpServerSpec, McpSession, PluginId, PluginNoticeMessage, ToolCall, ToolCallId,
    ToolContent, ToolOutcome, TurnId,
};
use serde_json::Value;
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

/// Long enough for a loaded runner, far below the test's 30 s limit.
pub(crate) const WAIT: Duration = Duration::from_secs(10);

/// The plugin's id.
pub(crate) const PLUGIN: &str = "jarvis.agenda";

/// A started server and the notices it sends.
pub(crate) struct Agenda {
    session: Box<dyn McpSession>,
    pub(crate) notices: mpsc::Receiver<(PluginId, PluginNoticeMessage)>,
}

impl Agenda {
    /// Starts the server over the data folder `data`, with `settings` as
    /// the plugin host passes them.
    pub(crate) async fn start(data: &std::path::Path, settings: &[(&str, &str)]) -> Self {
        let (sender, notices) = mpsc::channel(8);
        let mut env = vec![(
            "JARVIS_DATA_DIR".to_owned(),
            data.to_string_lossy().into_owned(),
        )];
        env.extend(
            settings
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned())),
        );
        let server = McpServerSpec {
            name: "agenda".to_owned(),
            command: env!("CARGO_BIN_EXE_jarvis-agenda").to_owned(),
            args: Vec::new(),
            env,
        };
        let session = timeout(
            WAIT,
            StdioLauncher.start(&PluginId::new(PLUGIN), &server, sender),
        )
        .await
        .expect("the start took too long")
        .expect("the agenda server starts");
        Self { session, notices }
    }

    /// Calls `tool`; gives its text and whether it succeeded.
    pub(crate) async fn call(&self, tool: &str, arguments: Value) -> (String, bool) {
        let request = ToolCall {
            id: ToolCallId::new(format!("call-{tool}")),
            plugin_id: PluginId::new(PLUGIN),
            tool: tool.to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        };
        let result = timeout(
            WAIT,
            self.session
                .call(&TurnId::new("t-agenda"), &request, CancellationToken::new()),
        )
        .await
        .expect("the call took too long");
        let Some(ToolContent::Text { text }) = result.content.first() else {
            panic!("no text in {result:?}");
        };
        (text.clone(), result.outcome == ToolOutcome::Done)
    }
}

/// `minutes` from now, as local date and time in UTC, `2026-12-10T09:05`.
pub(crate) fn in_minutes(minutes: i64) -> String {
    jiff::Timestamp::now()
        .checked_add(jiff::SignedDuration::from_mins(minutes))
        .expect("a time")
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .strftime("%Y-%m-%dT%H:%M")
        .to_string()
}
