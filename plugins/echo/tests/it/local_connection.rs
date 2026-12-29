//! A local connection (`connection.add_local`) against this test plugin: a
//! real child process started over stdio with its environment from the vault,
//! and the failures `command_not_found` and `vault_unavailable`.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::collections::HashMap;
use std::sync::Arc;

use jarvis_plugins::{Browser, HttpConnector};
use jarvis_protocol::{
    ConnectError, Connection, ConnectionArgument, ConnectionCommand, ConnectionEnvName,
    ConnectionFailure, ConnectionId, ConnectionSecret, ConnectionText, ConnectionVault, Lang,
    McpConnector, StoreError, ToolCall, ToolCallId, ToolContent, ToolOutcome, TurnId,
};
use tokio_util::sync::CancellationToken;

#[derive(Default)]
struct StaticVault(HashMap<(ConnectionId, ConnectionSecret), String>);

impl ConnectionVault for StaticVault {
    fn load(
        &self,
        id: &ConnectionId,
        secret: &ConnectionSecret,
    ) -> Result<Option<String>, StoreError> {
        Ok(self.0.get(&(id.clone(), secret.clone())).cloned())
    }

    fn save(
        &self,
        _id: &ConnectionId,
        _secret: &ConnectionSecret,
        _value: &str,
    ) -> Result<(), StoreError> {
        Ok(())
    }

    fn clear(&self, _id: &ConnectionId, _secret: &ConnectionSecret) -> Result<(), StoreError> {
        Ok(())
    }
}

struct NoBrowser;

impl Browser for NoBrowser {
    fn open(&self, _url: &str) -> Result<(), String> {
        Err("a local connection opens no browser".to_owned())
    }
}

fn connector(vault: StaticVault) -> HttpConnector {
    HttpConnector::new(
        Arc::new(vault) as Arc<dyn ConnectionVault>,
        Arc::new(NoBrowser),
    )
}

fn local(id: &str, program: &str, env: &[&str]) -> Connection {
    let env = env
        .iter()
        .map(|name| ConnectionEnvName::new(name).expect("valid env name"))
        .collect();
    Connection::local(
        ConnectionId::new(id),
        ConnectionText::new("Echo").expect("valid name"),
        ConnectionCommand::new(program).expect("valid command"),
        vec![ConnectionArgument::new("--test").expect("valid arg")],
        env,
    )
    .expect("valid local connection")
}

#[tokio::test]
async fn connects_to_a_local_program_and_calls_its_tool() {
    let connection = local(
        "local-echo",
        env!("CARGO_BIN_EXE_jarvis-echo"),
        &["ECHO_KEY"],
    );
    let Connection::Local { id, env, .. } = &connection else {
        panic!("not a local connection");
    };
    let mut entries = HashMap::new();
    entries.insert(
        (id.clone(), ConnectionSecret::Environment(env[0].clone())),
        "value".to_owned(),
    );
    let session = connector(StaticVault(entries))
        .connect(&connection)
        .await
        .unwrap();
    let names: Vec<&str> = session
        .tools()
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert!(names.contains(&"echo.say"), "{names:?}");
    let call = ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: id.owner(),
        tool: "echo.say".to_owned(),
        arguments: serde_json::json!({ "text": "salut" }),
        decision: None,
        summary: None,
        label: None,
    };
    let result = session
        .call(
            &TurnId::new("t1"),
            Lang::Fr,
            &call,
            CancellationToken::new(),
        )
        .await;
    assert_eq!(result.outcome, ToolOutcome::Done, "{result:?}");
    let Some(ToolContent::Text { text }) = result.content.first() else {
        panic!("no text in {result:?}");
    };
    assert_eq!(text, "salut");
    session.stop().await;
}

#[tokio::test]
async fn a_missing_program_is_command_not_found() {
    let vendor = "jarvis-no-such-local-program-917";
    let connection = local("missing", vendor, &[]);
    let failed = connector(StaticVault::default()).connect(&connection).await;
    assert!(
        matches!(
            failed,
            Err(ConnectError::Failed {
                failure: ConnectionFailure::CommandNotFound,
                ..
            })
        ),
        "{:?}",
        failed.err()
    );
}

#[tokio::test]
async fn a_missing_variable_value_is_vault_unavailable() {
    let connection = local(
        "no-secret",
        env!("CARGO_BIN_EXE_jarvis-echo"),
        &["MISSING_KEY"],
    );
    let failed = connector(StaticVault::default()).connect(&connection).await;
    assert!(
        matches!(
            failed,
            Err(ConnectError::Failed {
                failure: ConnectionFailure::VaultUnavailable,
                ..
            })
        ),
        "{:?}",
        failed.err()
    );
}
