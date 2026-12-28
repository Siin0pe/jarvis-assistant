//! The connections' host with a fake connector, a fake engine and a store
//! in memory: add, connect with and without a sign-in, a failure, a lost
//! server, disconnect, remove, the silent start.

use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{CatalogueId, ConnectionFailure, CoreSettings, EventEnvelope, Lang};
use parking_lot::Mutex;
use tokio::sync::broadcast;

use super::*;

mod fakes;
mod linked;

use fakes::{FakeConnector, FakeServers, MemoryStore, Script};

#[expect(
    dead_code,
    reason = "shared with tests/it, which reads the turn's span"
)]
#[path = "../../tests/support/logs.rs"]
mod logs;

struct Setup {
    host: ConnectionHost,
    connector: Arc<FakeConnector>,
    servers: Arc<FakeServers>,
    store: Arc<MemoryStore>,
    bus: EventBus,
    events: broadcast::Receiver<EventEnvelope>,
}

fn setup(script: Script, recorded: Vec<Connection>) -> Setup {
    let connector = Arc::new(FakeConnector(Mutex::new(script)));
    let servers = Arc::new(FakeServers::default());
    let store = Arc::new(MemoryStore::default());
    let bus = EventBus::new();
    let events = bus.subscribe();
    let host = ConnectionHost::new(
        Arc::clone(&connector) as Arc<dyn McpConnector>,
        Arc::clone(&servers) as Arc<dyn ServerHost>,
        Arc::clone(&store) as Arc<dyn ConnectionStore>,
        bus.clone(),
        recorded,
    );
    Setup {
        host,
        connector,
        servers,
        store,
        bus,
        events,
    }
}

fn url() -> ConnectionUrl {
    ConnectionUrl::parse("https://mcp.example.com/agenda").unwrap()
}

fn name() -> ConnectionText {
    ConnectionText::new("Agenda").unwrap()
}

async fn added(host: &ConnectionHost) -> ConnectionId {
    let CommandOutcome::Connection { connection } = host.add(name(), url(), None).await.unwrap()
    else {
        panic!("not a connection");
    };
    connection.connection.id
}

/// The states published for `id`, until `last` comes.
async fn states_until(
    events: &mut broadcast::Receiver<EventEnvelope>,
    id: &ConnectionId,
    last: fn(&ConnectionState) -> bool,
) -> Vec<ConnectionState> {
    let mut seen = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let envelope = events.recv().await.unwrap();
            if let Event::ConnectionState {
                connection_id,
                state,
            } = envelope.event
                && &connection_id == id
            {
                let done = last(&state);
                seen.push(state);
                if done {
                    return;
                }
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no final state, saw {seen:?}"));
    seen
}

fn is_settled(state: &ConnectionState) -> bool {
    matches!(
        state,
        ConnectionState::Connected { .. }
            | ConnectionState::Failed { .. }
            | ConnectionState::Disconnected
    )
}

#[tokio::test]
async fn an_added_connection_is_recorded_disconnected_and_its_address_only_once() {
    let mut setup = setup(Script::default(), Vec::new());
    let id = added(&setup.host).await;
    assert_eq!(setup.store.saved.lock().len(), 1);
    assert_eq!(
        states_until(&mut setup.events, &id, is_settled).await,
        [ConnectionState::Disconnected]
    );
    assert_eq!(
        setup.host.add(name(), url(), None).await.err(),
        Some(CommandError::ConnectionExists { connection_id: id })
    );
}

#[tokio::test]
async fn a_connection_that_cannot_be_recorded_is_not_kept() {
    let connector = Arc::new(FakeConnector::default());
    let host = ConnectionHost::new(
        connector,
        Arc::new(FakeServers::default()),
        Arc::new(MemoryStore {
            refuses: true,
            ..MemoryStore::default()
        }),
        EventBus::new(),
        Vec::new(),
    );
    assert_eq!(
        host.add(name(), url(), None).await.err(),
        Some(CommandError::ConnectionsUnavailable)
    );
    assert_eq!(host.list(), Vec::<ConnectionInfo>::new());
}

#[tokio::test]
async fn connects_after_a_sign_in_and_gives_untrusted_tools_to_the_gate() {
    let mut setup = setup(
        Script {
            asks_sign_in: true,
            ..Script::default()
        },
        Vec::new(),
    );
    let id = added(&setup.host).await;
    setup.host.connect(&id).await.unwrap();
    let states = states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;
    assert_eq!(
        states[1..4],
        [
            ConnectionState::Connecting,
            ConnectionState::Authorizing,
            ConnectionState::Connecting,
        ]
    );
    let ConnectionState::Connected { tools } = &states[4] else {
        panic!("{states:?}");
    };
    assert_eq!(tools[0].name, "agenda.today");
    let attached = setup.servers.attached.lock();
    let (owner, _, policies) = &attached[0];
    assert_eq!(owner, &id.owner());
    assert!(policies[0].untrusted_output);
    assert!(
        !policies[0].access.reads_only(),
        "a server's claims are not trusted"
    );
    assert_eq!(
        tools[0].confirm, policies[0].confirm,
        "the published tool asks as the gate does"
    );
    assert!(
        policies[0].confirm.is_some(),
        "a connection's tool asks by default"
    );
}

#[tokio::test]
async fn a_known_servers_tool_with_no_words_is_logged_and_another_servers_is_not() {
    let gmail = catalogue::entries()
        .into_iter()
        .find(|entry| entry.id == CatalogueId::Gmail)
        .unwrap()
        .url;
    for (address, logged) in [(gmail, true), (url(), false)] {
        let (captured, _guard) = logs::Captured::start();
        let mut setup = setup(Script::default(), Vec::new());
        let added = setup.host.add(name(), address, None).await.unwrap();
        let CommandOutcome::Connection { connection } = added else {
            panic!("not a connection");
        };
        let id = connection.connection.id;
        setup.host.connect(&id).await.unwrap();
        states_until(&mut setup.events, &id, |state| {
            matches!(state, ConnectionState::Connected { .. })
        })
        .await;
        let warned = captured.lines().iter().any(|line| {
            line["level"] == "WARN" && line["fields"]["tools"] == r#"["agenda.today"]"#
        });
        assert_eq!(warned, logged, "{}", captured.text());
    }
}

#[tokio::test]
async fn a_sign_in_uses_the_language_in_force_when_it_runs() {
    let mut setup = setup(
        Script {
            asks_sign_in: true,
            ..Script::default()
        },
        Vec::new(),
    );
    setup.bus.publish(
        None,
        Event::SettingsChanged {
            settings: CoreSettings {
                language: Lang::En,
                ..CoreSettings::default()
            },
        },
    );
    let id = added(&setup.host).await;
    setup.host.connect(&id).await.unwrap();
    states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;
    assert_eq!(setup.connector.0.lock().languages, [Lang::En]);
}

#[tokio::test]
async fn at_start_a_server_that_asks_a_sign_in_stays_disconnected_without_a_browser() {
    let connection = Connection {
        id: ConnectionId::new("c1"),
        name: name(),
        url: url(),
        publisher: None,
    };
    let mut setup = setup(
        Script {
            asks_sign_in: true,
            ..Script::default()
        },
        vec![connection],
    );
    setup.host.start();
    let id = ConnectionId::new("c1");
    let states = states_until(&mut setup.events, &id, is_settled).await;
    assert_eq!(states.last(), Some(&ConnectionState::Disconnected));
    assert_eq!(setup.connector.0.lock().authorizations, 0);
}

#[tokio::test]
async fn a_refused_sign_in_or_an_unreachable_server_is_a_failure() {
    let mut setup = setup(
        Script {
            asks_sign_in: true,
            refuses_sign_in: true,
            ..Script::default()
        },
        Vec::new(),
    );
    let id = added(&setup.host).await;
    setup.host.connect(&id).await.unwrap();
    let states = states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Failed { .. })
    })
    .await;
    assert_eq!(
        states.last(),
        Some(&ConnectionState::Failed {
            failure: ConnectionFailure::AuthorizationRefused
        })
    );

    setup.connector.0.lock().unreachable = true;
    setup.host.connect(&id).await.unwrap();
    let states = states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Failed { .. })
    })
    .await;
    assert_eq!(
        states.last(),
        Some(&ConnectionState::Failed {
            failure: ConnectionFailure::Unreachable
        })
    );
}

#[tokio::test]
async fn a_server_that_goes_away_is_lost_and_its_tools_removed() {
    let mut setup = setup(Script::default(), Vec::new());
    let id = added(&setup.host).await;
    setup.host.connect(&id).await.unwrap();
    states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;
    let gone = setup.connector.0.lock().last.clone().unwrap();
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
    assert!(setup.servers.attached.lock().is_empty());
}

#[tokio::test]
async fn disconnect_removes_the_tools_and_forgets_the_tokens_and_remove_the_record() {
    let mut setup = setup(
        Script {
            asks_sign_in: true,
            ..Script::default()
        },
        Vec::new(),
    );
    let id = added(&setup.host).await;
    setup.host.connect(&id).await.unwrap();
    states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;

    setup.host.disconnect(&id).await.unwrap();
    assert!(setup.servers.attached.lock().is_empty());
    assert_eq!(
        setup.connector.0.lock().forgotten,
        std::slice::from_ref(&id)
    );
    assert_eq!(
        setup.connector.0.lock().signed_in,
        Vec::<ConnectionId>::new()
    );
    assert_eq!(setup.host.list()[0].state, ConnectionState::Disconnected);

    setup.host.remove(&id).await.unwrap();
    assert_eq!(setup.host.list(), Vec::<ConnectionInfo>::new());
    assert!(setup.store.saved.lock().is_empty());
    let removed = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Event::ConnectionRemoved { connection_id } =
                setup.events.recv().await.unwrap().event
            {
                return connection_id;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(removed, id);
    assert_eq!(
        setup.host.connect(&id).await.err(),
        Some(CommandError::UnknownConnection { connection_id: id })
    );
}

#[tokio::test]
async fn the_hosts_commands_are_answered_and_others_given_back() {
    let setup = setup(Script::default(), Vec::new());
    let listed = setup
        .host
        .try_handle(Command::ConnectionList)
        .await
        .unwrap();
    assert_eq!(
        listed,
        CommandOutcome::Connections {
            connections: Vec::new()
        }
    );
    let catalogue = setup
        .host
        .try_handle(Command::ConnectionCatalogue)
        .await
        .unwrap();
    assert!(matches!(
        catalogue,
        CommandOutcome::ConnectionCatalogue { entries } if entries.len() == 6
    ));
    let inspected = setup
        .host
        .try_handle(Command::ConnectionInspect { url: url() })
        .await
        .unwrap();
    assert!(matches!(
        inspected,
        CommandOutcome::ConnectionMetadata { .. }
    ));
    assert_eq!(
        setup.host.try_handle(Command::PluginList).await.err(),
        Some(Command::PluginList)
    );
}

#[tokio::test]
async fn a_connection_the_user_confirmed_is_recorded_then_signed_in_once() {
    use jarvis_protocol::{CORE_PLUGIN, Decision, PluginId, ToolCall, ToolCallId};

    use crate::connections_tool::{CONNECTIONS_ADD, ConnectionLink, start};

    let mut setup = setup(
        Script {
            asks_sign_in: true,
            ..Script::default()
        },
        Vec::new(),
    );
    let link = ConnectionLink::default();
    setup.host.answer_tool(&link);
    let call = ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(CORE_PLUGIN),
        tool: CONNECTIONS_ADD.to_owned(),
        arguments: serde_json::json!({ "url": url().as_str() }),
        decision: Some(Decision::Ask),
        summary: None,
        label: None,
    };
    let said = start(&link, &call).await.unwrap().ended().await.unwrap();
    assert!(said.contains("mcp.example.com"), "{said}");
    let listed = setup.host.list();
    let [info] = listed.as_slice() else {
        panic!("{listed:?}");
    };
    assert_eq!(info.connection.url, url());
    assert_eq!(
        info.connection.publisher, None,
        "the model claims no publisher"
    );
    assert_eq!(setup.store.saved.lock().len(), 1);
    states_until(&mut setup.events, &info.connection.id, |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;
    assert_eq!(setup.connector.0.lock().authorizations, 1);

    assert!(start(&link, &call).await.is_err(), "the same address twice");
    assert_eq!(setup.host.list().len(), 1);
}

#[tokio::test]
async fn a_known_server_this_build_cannot_sign_in_to_is_not_offered() {
    let gmail = catalogue::entries()
        .into_iter()
        .find(|entry| entry.id == CatalogueId::Gmail)
        .unwrap();
    let script = Script {
        no_client_for: Some(gmail.url),
        ..Script::default()
    };
    let answered = setup(script, Vec::new())
        .host
        .try_handle(Command::ConnectionCatalogue)
        .await
        .unwrap();
    let CommandOutcome::ConnectionCatalogue { entries } = answered else {
        panic!("{answered:?}");
    };
    let offered: Vec<CatalogueId> = entries.iter().map(|entry| entry.id).collect();
    assert_eq!(
        offered,
        [
            CatalogueId::GoogleCalendar,
            CatalogueId::GoogleDrive,
            CatalogueId::GoogleSheets,
            CatalogueId::GoogleDocs,
            CatalogueId::GoogleSlides,
        ]
    );
}
