//! Local MCP servers the user adds as a program (`connection.add_local`):
//! the native dialog, the vault before the record, the reduced tools, the
//! restarts and the removal.

use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{
    CommandOutcome, Connection, ConnectionArgument, ConnectionCommand, ConnectionConsent,
    ConnectionEnvName, ConnectionEnvValue, ConnectionEnvVariable, ConnectionFailure,
    ConnectionSecret,
};
use tokio::sync::Notify;

use super::fakes::FakeConsent;
use super::{
    Command, CommandError, ConnectionId, ConnectionInfo, ConnectionState, ConnectionText,
    PermissionReason, Script, Setup, setup, states_until,
};
use crate::connections_tool::ConnectionLink;

fn attach_consent(setup: &Setup, allow: bool) -> Arc<FakeConsent> {
    let consent = Arc::new(FakeConsent::new(allow));
    let _host = setup
        .host
        .clone()
        .with_consent(Arc::clone(&consent) as Arc<dyn ConnectionConsent>);
    consent
}

fn command() -> ConnectionCommand {
    ConnectionCommand::new("npx").unwrap()
}

fn args() -> Vec<ConnectionArgument> {
    vec![ConnectionArgument::new("-y").unwrap()]
}

fn variables() -> Vec<ConnectionEnvVariable> {
    vec![
        ConnectionEnvVariable {
            name: ConnectionEnvName::new("NOTES_KEY").unwrap(),
            value: ConnectionEnvValue::new("s3cr3t").unwrap(),
        },
        ConnectionEnvVariable {
            name: ConnectionEnvName::new("NOTES_URL").unwrap(),
            value: ConnectionEnvValue::new("https://notes.example").unwrap(),
        },
    ]
}

fn secret(name: &str) -> ConnectionSecret {
    ConnectionSecret::Environment(ConnectionEnvName::new(name).unwrap())
}

async fn add_local(setup: &Setup) -> ConnectionId {
    let CommandOutcome::Connection { connection } = setup
        .host
        .add_local(
            ConnectionText::new("Notes").unwrap(),
            command(),
            args(),
            variables(),
        )
        .await
        .unwrap()
    else {
        panic!("not a connection");
    };
    connection.connection.id().clone()
}

async fn connected(setup: &mut Setup, id: &ConnectionId) {
    setup.host.connect(id).await.unwrap();
    states_until(&mut setup.events, id, |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;
}

#[tokio::test]
async fn add_local_shows_the_command_then_keeps_variable_values_only_in_the_vault() {
    let setup = setup(Script::default(), Vec::new());
    let consent = attach_consent(&setup, true);
    let id = add_local(&setup).await;
    assert_eq!(
        consent.seen.lock()[0],
        ("npx".to_owned(), vec!["-y".to_owned()])
    );
    assert_eq!(setup.host.list()[0].state, ConnectionState::Disconnected);
    let saved = setup.store.saved.lock().clone();
    let [saved] = saved.as_slice() else {
        panic!("not one connection");
    };
    let Connection::Local {
        command: saved_command,
        args: saved_args,
        env: saved_env,
        ..
    } = saved
    else {
        panic!("not a local connection");
    };
    assert_eq!(saved_command.as_str(), "npx");
    assert_eq!(saved_args.len(), 1);
    assert_eq!(
        saved_env,
        &[
            ConnectionEnvName::new("NOTES_KEY").unwrap(),
            ConnectionEnvName::new("NOTES_URL").unwrap()
        ]
    );
    {
        let values = setup.vault.values.lock();
        assert_eq!(
            values
                .get(&(id.clone(), secret("NOTES_KEY")))
                .map(String::as_str),
            Some("s3cr3t")
        );
        assert_eq!(
            values
                .get(&(id.clone(), secret("NOTES_URL")))
                .map(String::as_str),
            Some("https://notes.example")
        );
        assert!(!values.values().any(|value| value == "npx"));
    }
    assert_eq!(
        setup
            .host
            .add_local(
                ConnectionText::new("Notes again").unwrap(),
                command(),
                args(),
                variables(),
            )
            .await
            .err(),
        Some(CommandError::ConnectionExists { connection_id: id })
    );
}

#[tokio::test]
async fn add_local_records_nothing_when_the_dialog_is_refused_or_absent() {
    let refused = setup(Script::default(), Vec::new());
    let consent = attach_consent(&refused, false);
    assert_eq!(
        refused
            .host
            .add_local(
                ConnectionText::new("Notes").unwrap(),
                command(),
                args(),
                variables(),
            )
            .await
            .err(),
        Some(CommandError::ConnectionNotConfirmed)
    );
    assert_eq!(consent.seen.lock().len(), 1);
    assert!(refused.store.saved.lock().is_empty());
    assert!(refused.vault.values.lock().is_empty());
    assert_eq!(refused.host.list(), [] as [ConnectionInfo; 0]);

    let absent = setup(Script::default(), Vec::new());
    assert_eq!(
        absent
            .host
            .add_local(
                ConnectionText::new("Notes").unwrap(),
                command(),
                args(),
                variables(),
            )
            .await
            .err(),
        Some(CommandError::ConnectionNotConfirmed)
    );
    assert!(absent.store.saved.lock().is_empty());
    assert!(absent.vault.values.lock().is_empty());
}

#[tokio::test]
async fn a_record_failure_after_the_vault_erases_the_values_it_wrote() {
    let setup = setup(Script::default(), Vec::new());
    attach_consent(&setup, true);
    setup
        .store
        .refuses
        .store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(
        setup
            .host
            .add_local(
                ConnectionText::new("Notes").unwrap(),
                command(),
                args(),
                variables(),
            )
            .await
            .err(),
        Some(CommandError::ConnectionsUnavailable)
    );
    assert!(setup.vault.values.lock().is_empty());
    assert_eq!(setup.host.list(), [] as [ConnectionInfo; 0]);
}

#[tokio::test]
async fn a_vault_that_refuses_a_value_records_nothing() {
    let setup = setup(Script::default(), Vec::new());
    attach_consent(&setup, true);
    setup
        .vault
        .refuses_write
        .store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(
        setup
            .host
            .add_local(
                ConnectionText::new("Notes").unwrap(),
                command(),
                args(),
                variables(),
            )
            .await
            .err(),
        Some(CommandError::ConnectionFailed {
            failure: ConnectionFailure::VaultUnavailable
        })
    );
    assert!(setup.vault.values.lock().is_empty());
    assert!(setup.store.saved.lock().is_empty());
    assert_eq!(setup.host.list(), [] as [ConnectionInfo; 0]);
}

#[tokio::test]
async fn local_tools_ask_by_default_allow_always_and_are_untrusted() {
    let mut setup = setup(Script::default(), Vec::new());
    attach_consent(&setup, true);
    let id = add_local(&setup).await;
    connected(&mut setup, &id).await;
    let attached = setup.servers.attached.lock();
    let (_, _, policies) = &attached[0];
    assert_eq!(policies[0].confirm, Some(PermissionReason::OnlineService));
    assert!(
        !policies[0].confirm.unwrap().this_time_only(),
        "« Toujours » stays allowed"
    );
    assert!(policies[0].untrusted_output);
    assert!(!policies[0].access.reads_only());
}

#[tokio::test]
async fn a_local_server_restarts_three_times_then_is_given_up() {
    let mut setup = setup(Script::default(), Vec::new());
    attach_consent(&setup, true);
    let id = add_local(&setup).await;
    connected(&mut setup, &id).await;
    assert_eq!(setup.connector.0.lock().local_connects, 1);
    for restart in 1..=3 {
        let gone = setup
            .connector
            .0
            .lock()
            .last
            .clone()
            .expect("a running session");
        gone.cancel();
        states_until(&mut setup.events, &id, |state| {
            matches!(state, ConnectionState::Connected { .. })
        })
        .await;
        assert_eq!(
            setup.connector.0.lock().local_connects,
            restart + 1,
            "restart {restart}"
        );
    }
    let gone = setup
        .connector
        .0
        .lock()
        .last
        .clone()
        .expect("a running session");
    gone.cancel();
    let states = states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Failed { .. })
    })
    .await;
    assert_eq!(
        states.last(),
        Some(&ConnectionState::Failed {
            failure: ConnectionFailure::Lost
        })
    );
    assert_eq!(setup.connector.0.lock().local_connects, 4);
    assert!(setup.servers.attached.lock().is_empty());
}

#[tokio::test]
async fn removing_during_a_restart_cancels_the_wait_and_the_launch() {
    let mut setup = setup(Script::default(), Vec::new());
    attach_consent(&setup, true);
    let id = add_local(&setup).await;
    connected(&mut setup, &id).await;
    let hold = Arc::new(Notify::new());
    setup.connector.0.lock().hold_connect = Some(Arc::clone(&hold));
    let gone = setup
        .connector
        .0
        .lock()
        .last
        .clone()
        .expect("a running session");
    gone.cancel();
    states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Connecting)
    })
    .await;
    // The restart awaits the connector; removal drops that wait.
    tokio::time::timeout(Duration::from_secs(5), async {
        while setup.connector.0.lock().local_connects < 2 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the restart reached the connector");
    tokio::time::timeout(Duration::from_secs(5), setup.host.remove(&id))
        .await
        .expect("the removal ends")
        .unwrap();
    assert_eq!(setup.host.list(), [] as [ConnectionInfo; 0]);
    assert!(setup.store.saved.lock().is_empty());
    assert!(setup.servers.attached.lock().is_empty());
    assert_eq!(setup.connector.0.lock().local_connects, 2);
    assert!(setup.vault.values.lock().is_empty());
}

#[tokio::test]
async fn disconnect_keeps_local_variables_and_removal_erases_them() {
    let mut setup = setup(Script::default(), Vec::new());
    attach_consent(&setup, true);
    let id = add_local(&setup).await;
    connected(&mut setup, &id).await;
    setup.host.disconnect(&id).await.unwrap();
    assert_eq!(
        setup
            .vault
            .values
            .lock()
            .get(&(id.clone(), secret("NOTES_KEY")))
            .map(String::as_str),
        Some("s3cr3t")
    );
    setup
        .vault
        .refuses_clear
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let (captured, _guard) = super::logs::Captured::start();
    setup.host.remove(&id).await.unwrap();
    assert_eq!(setup.host.list(), [] as [ConnectionInfo; 0]);
    assert!(setup.store.saved.lock().is_empty());
    assert!(
        captured.lines().iter().any(|line| {
            line["level"] == "WARN"
                && line["fields"]["message"] == "a local connection's variable could not be erased"
        }),
        "{}",
        captured.text()
    );
}

#[tokio::test]
async fn a_local_server_is_connected_through_the_command() {
    let setup = setup(Script::default(), Vec::new());
    attach_consent(&setup, true);
    let outcome = setup
        .host
        .try_handle(Command::ConnectionAddLocal {
            name: ConnectionText::new("Notes").unwrap(),
            command: command(),
            args: args(),
            env: variables(),
        })
        .await
        .unwrap();
    let CommandOutcome::Connection { connection } = outcome else {
        panic!("not a connection");
    };
    assert_eq!(connection.state, ConnectionState::Disconnected);
}

#[tokio::test]
async fn the_model_reads_only_a_local_servers_name_and_cannot_add_a_program() {
    let setup = setup(Script::default(), Vec::new());
    attach_consent(&setup, true);
    let _id = add_local(&setup).await;
    let link = ConnectionLink::default();
    setup.host.answer_tool(&link);
    let known = link.known();
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].name.as_str(), "Notes");
    assert!(!known[0].connected);
    let bad = serde_json::json!({ "url": "npx -y @example/notes" });
    assert!(crate::connections_tool::Proposed::read(&bad).is_err());
}
