//! The plugin host's MCP client (`jarvis-plugins`) against this test plugin,
//! started as a real child process.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_plugins::{PLUGIN_EXIT_GRACE, StdioLauncher};
use jarvis_protocol::{
    AccountId, AccountToken, EngineError, Lang, McpLauncher, McpServerSpec, McpSession,
    PluginAccounts, PluginId, PluginNoticeMessage, PluginTokens, ToolCall, ToolCallId, ToolContent,
    ToolOutcome, ToolResult, TurnId,
};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

/// Long enough for a loaded runner, far below the test's 30 s limit.
const WAIT: Duration = Duration::from_secs(10);

type Notices = mpsc::Receiver<(PluginId, PluginNoticeMessage)>;

fn server(command: &str) -> McpServerSpec {
    McpServerSpec {
        name: "echo".to_owned(),
        prepare_cards: false,
        home_read: None,
        command: command.to_owned(),
        args: Vec::new(),
        env: Vec::new(),
        accounts: None,
    }
}

async fn start() -> (Box<dyn McpSession>, Notices) {
    start_with(Vec::new()).await
}

async fn start_with(env: Vec<(String, String)>) -> (Box<dyn McpSession>, Notices) {
    let (sender, notices) = mpsc::channel(8);
    let spec = McpServerSpec {
        env,
        ..server(env!("CARGO_BIN_EXE_jarvis-echo"))
    };
    let session = timeout(
        WAIT,
        StdioLauncher.start(&PluginId::new("jarvis.echo"), &spec, sender),
    )
    .await
    .expect("the start took too long")
    .expect("the echo server starts");
    (session, notices)
}

fn call(tool: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new(format!("call-{tool}")),
        plugin_id: PluginId::new("jarvis.echo"),
        tool: tool.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

async fn run(session: &dyn McpSession, tool: &str, arguments: Value) -> ToolResult {
    timeout(
        WAIT,
        session.call(
            &TurnId::new("t-7"),
            Lang::Fr,
            &call(tool, arguments),
            CancellationToken::new(),
        ),
    )
    .await
    .expect("the call took too long")
}

fn text(result: &ToolResult) -> &str {
    match result.content.first() {
        Some(ToolContent::Text { text }) => text,
        other => panic!("no text in {other:?}"),
    }
}

async fn next_notice(notices: &mut Notices) -> PluginNoticeMessage {
    let (plugin, message) = timeout(WAIT, notices.recv())
        .await
        .expect("no notice in time")
        .expect("the notice queue closed");
    assert_eq!(plugin.as_str(), "jarvis.echo");
    message
}

#[tokio::test]
async fn lists_its_tools_and_answers_with_the_turn_id() {
    let (session, _notices) = start().await;
    let names: Vec<&str> = session
        .tools()
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "echo.say",
            "echo.turn",
            "echo.account",
            "echo.wait",
            "echo.notify",
            "echo.crash"
        ]
    );
    assert_eq!(session.tools()[0].input_schema["required"], json!(["text"]));

    let said = run(session.as_ref(), "echo.say", json!({ "text": "salut" })).await;
    assert_eq!(said.outcome, ToolOutcome::Done);
    assert_eq!(said.call_id.as_str(), "call-echo.say");
    assert_eq!(text(&said), "salut");

    let turn = run(session.as_ref(), "echo.turn", json!({})).await;
    assert_eq!(text(&turn), "t-7");

    let refused = run(session.as_ref(), "echo.say", json!(["not", "an", "object"])).await;
    assert_eq!(refused.outcome, ToolOutcome::Failed);
    session.stop().await;
}

struct ShortToken;

#[async_trait]
impl PluginAccounts for ShortToken {
    async fn tokens(&self, _plugin_id: &PluginId) -> Vec<AccountToken> {
        vec![AccountToken {
            account_id: AccountId::new("echo"),
            token: Some("short-token".to_owned()),
        }]
    }
}

#[tokio::test]
async fn the_short_account_token_arrives_in_meta_and_not_in_the_environment() {
    let (sender, _notices) = mpsc::channel(8);
    let spec = McpServerSpec {
        accounts: Some(PluginTokens::new(Arc::new(ShortToken))),
        ..server(env!("CARGO_BIN_EXE_jarvis-echo"))
    };
    assert!(
        spec.env.is_empty(),
        "the token must not travel in the environment"
    );
    let session = timeout(
        WAIT,
        StdioLauncher.start(&PluginId::new("jarvis.echo"), &spec, sender),
    )
    .await
    .expect("the start took too long")
    .expect("the echo server starts");
    let got = run(session.as_ref(), "echo.account", json!({})).await;
    assert_eq!(text(&got), "echo:11");
    session.stop().await;

    let (session, _notices) = start().await;
    let none = run(session.as_ref(), "echo.account", json!({})).await;
    assert_eq!(text(&none), "none");
    session.stop().await;
}

#[tokio::test]
async fn a_cancelled_call_returns_at_once_and_tells_the_server() {
    let (session, mut notices) = start().await;
    let cancel = CancellationToken::new();
    let (turn_id, wait) = (TurnId::new("t-7"), call("echo.wait", json!({})));
    let waiting = session.call(&turn_id, Lang::Fr, &wait, cancel.clone());
    let canceller = async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        cancel.cancel();
    };
    let (result, ()) = timeout(WAIT, async { tokio::join!(waiting, canceller) })
        .await
        .expect("the cancelled call did not return");
    assert_eq!(result.outcome, ToolOutcome::Failed);
    assert_eq!(text(&result), "the call was cancelled");
    // The server saw `notifications/cancelled`: its handler's token fired.
    let told = next_notice(&mut notices).await;
    assert!(
        matches!(&told, PluginNoticeMessage::Show(notice) if notice.text.get(Lang::En) == "cancelled"),
        "{told:?}"
    );
    session.stop().await;
}

#[tokio::test]
async fn a_notice_reaches_the_core() {
    let (session, mut notices) = start().await;
    let sent = run(
        session.as_ref(),
        "echo.notify",
        json!({ "text": "bonjour" }),
    )
    .await;
    assert_eq!(text(&sent), "sent");
    let notice = next_notice(&mut notices).await;
    assert!(
        matches!(&notice, PluginNoticeMessage::Show(notice) if notice.text.get(Lang::Fr) == "bonjour"),
        "{notice:?}"
    );
    session.stop().await;
}

#[tokio::test]
async fn a_crash_is_reported_with_its_last_error_line() {
    let (session, _notices) = start().await;
    let crashed = run(session.as_ref(), "echo.crash", json!({})).await;
    assert_eq!(crashed.outcome, ToolOutcome::Failed, "{crashed:?}");
    let exit = timeout(WAIT, session.stopped())
        .await
        .expect("no exit seen");
    assert!(exit.status.contains('3'), "{}", exit.status);
    assert_eq!(
        exit.last_error_line.as_deref(),
        Some("echo crashed on request")
    );
    // Every caller gets the same answer, at once.
    assert_eq!(
        timeout(WAIT, session.stopped()).await.expect("no exit"),
        exit
    );
    let after = run(session.as_ref(), "echo.say", json!({ "text": "encore" })).await;
    assert_eq!(after.outcome, ToolOutcome::Failed);
}

#[tokio::test]
async fn stop_ends_the_server() {
    let (session, _notices) = start().await;
    timeout(WAIT, session.stop())
        .await
        .expect("stop took too long");
    let exit = timeout(WAIT, session.stopped())
        .await
        .expect("no exit seen");
    // Its own exit, or the kill after the closed connection: whichever
    // came first, the server is gone and said nothing.
    assert!(
        exit.status.starts_with("exit") || exit.status.starts_with("closed the connection"),
        "{}",
        exit.status
    );
    assert_eq!(exit.last_error_line, None);
    let after = run(session.as_ref(), "echo.say", json!({ "text": "encore" })).await;
    assert_eq!(after.outcome, ToolOutcome::Failed);
    // A second stop does nothing.
    timeout(WAIT, session.stop())
        .await
        .expect("second stop took too long");
}

#[tokio::test]
async fn a_missing_program_is_an_error() {
    let (sender, _notices) = mpsc::channel(1);
    let started = StdioLauncher
        .start(
            &PluginId::new("jarvis.echo"),
            &server("/nonexistent/jarvis-echo"),
            sender,
        )
        .await;
    let Err(err) = started else {
        panic!("a missing program started");
    };
    assert!(
        matches!(&err, EngineError::Mcp { plugin_id, name, reason } if plugin_id.as_str() == "jarvis.echo" && name == "echo" && reason.starts_with("cannot start")),
        "{err}"
    );
}

#[tokio::test]
async fn a_stopped_server_finishes_on_its_own_before_it_would_be_killed() {
    // It lingers after its input closes, as a plugin that saves its state,
    // well within the grace a stop gives it.
    let linger = PLUGIN_EXIT_GRACE / 4;
    let (session, _notices) = start_with(vec![(
        jarvis_echo::LINGER_ENV.to_owned(),
        linger.as_millis().to_string(),
    )])
    .await;
    timeout(WAIT, session.stop())
        .await
        .expect("stop took too long");
    let exit = timeout(WAIT, session.stopped())
        .await
        .expect("no exit seen");
    // Its own exit code, 0, never a kill (a signal on Unix, a job's code on
    // Windows).
    assert!(exit.status.ends_with(": 0"), "{}", exit.status);
}
