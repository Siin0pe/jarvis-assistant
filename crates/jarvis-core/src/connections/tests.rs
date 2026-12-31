//! The connections' host with a fake connector, a fake engine and a store
//! in memory: add, connect with and without a sign-in, a failure, a lost
//! server, disconnect, remove, the silent start.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::mock::known_services;
use jarvis_protocol::{
    CatalogueId, ConnectionFailure, CoreSettings, Decision, EventEnvelope, Lang, PermissionRule,
    PermissionSettings, PermissionStore, ToolAsk, ToolCall, ToolCallId, ToolEffect, ToolPolicy,
    TurnId, UserDecision,
};
use parking_lot::Mutex;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

use super::*;
use crate::permissions::{OwnFolders, PermissionGate};
use crate::{PlanFacts, PlanGate};

mod fakes;
mod linked;
mod local;
mod service;

use fakes::{FakeConnector, FakeServers, MemoryStore, MemoryVault, Paths, PermissionSaves, Script};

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
    vault: Arc<MemoryVault>,
    gate: PermissionGate,
    permission_saves: Arc<PermissionSaves>,
    bus: EventBus,
    events: broadcast::Receiver<EventEnvelope>,
}

fn setup(script: Script, recorded: Vec<Connection>) -> Setup {
    setup_with_rules(Vec::new(), script, recorded)
}

fn setup_with_rules(
    rules: Vec<PermissionRule>,
    script: Script,
    recorded: Vec<Connection>,
) -> Setup {
    let connector = Arc::new(FakeConnector(Mutex::new(script)));
    let servers = Arc::new(FakeServers::default());
    let store = Arc::new(MemoryStore::default());
    let vault = Arc::new(MemoryVault::default());
    let bus = EventBus::new();
    let events = bus.subscribe();
    let permission_saves = Arc::new(PermissionSaves::default());
    let gate = PermissionGate::new(
        bus.clone(),
        Arc::new(Paths),
        Arc::clone(&permission_saves) as Arc<dyn PermissionStore>,
        OwnFolders {
            data: "/data/jarvis",
            models: "/data/jarvis/models",
            installation: &[],
        },
        PermissionSettings {
            revision: 0,
            rules,
            protected_folders: Vec::new(),
            forbidden_folders: Vec::new(),
            folder_deletion: false,
        },
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .expect("a valid permission gate");
    let host = ConnectionHost::new(
        Arc::clone(&connector) as Arc<dyn McpConnector>,
        Arc::clone(&servers) as Arc<dyn ServerHost>,
        Arc::clone(&store) as Arc<dyn ConnectionStore>,
        bus.clone(),
        recorded,
        Arc::new(known_services()),
    )
    .with_permissions(gate.clone())
    .with_vault(Arc::clone(&vault) as Arc<dyn ConnectionVault>);
    Setup {
        host,
        connector,
        servers,
        store,
        vault,
        gate,
        permission_saves,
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
    connection.connection.id().clone()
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
        Arc::new(MemoryStore::refusing()),
        EventBus::new(),
        Vec::new(),
        Arc::new(known_services()),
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
        policies[0].effect.changes,
        "a server's claims are not trusted"
    );
    assert_eq!(
        tools[0].effect, policies[0].effect,
        "the published tool asks as the gate does"
    );
    assert_eq!(
        policies[0].effect.ask,
        ToolAsk::EachTime,
        "an unknown server's tool asks each time"
    );
}

#[tokio::test]
async fn a_known_servers_tool_with_no_words_is_logged_and_another_servers_is_not() {
    let gmail = known_services()
        .entries()
        .find(|entry| entry.id == CatalogueId::new("gmail"))
        .unwrap()
        .url
        .clone();
    for (address, logged) in [(gmail, true), (url(), false)] {
        let (captured, _guard) = logs::Captured::start();
        let mut setup = setup(Script::default(), Vec::new());
        let added = setup.host.add(name(), address, None).await.unwrap();
        let CommandOutcome::Connection { connection } = added else {
            panic!("not a connection");
        };
        let id = connection.connection.id().clone();
        setup.host.connect(&id).await.unwrap();
        let states = states_until(&mut setup.events, &id, |state| {
            matches!(state, ConnectionState::Connected { .. })
        })
        .await;
        let Some(ConnectionState::Connected { tools }) = states.last() else {
            panic!("{states:?}");
        };
        // Both ask each time; only a known server's missing declaration warns.
        assert_eq!(tools[0].effect.ask, ToolAsk::EachTime);
        let warned = captured.lines().iter().any(|line| {
            line["level"] == "WARN" && line["fields"]["tools"] == r#"["agenda.today"]"#
        });
        assert_eq!(warned, logged, "{}", captured.text());
    }
}

#[tokio::test]
async fn a_catalogue_servers_tool_carries_its_suggestion_and_another_servers_none() {
    let known = known_services();
    let gmail = known
        .entries()
        .find(|entry| entry.id == CatalogueId::new("gmail"))
        .unwrap()
        .url
        .clone();
    let offered = known.suggestion(&gmail, "search_threads");
    assert!(offered.is_some());
    for (address, expected) in [(gmail, offered), (url(), None)] {
        let script = Script {
            tool: Some("search_threads"),
            ..Script::default()
        };
        let mut setup = setup(script, Vec::new());
        let added = setup.host.add(name(), address, None).await.unwrap();
        let CommandOutcome::Connection { connection } = added else {
            panic!("not a connection");
        };
        let id = connection.connection.id().clone();
        setup.host.connect(&id).await.unwrap();
        let states = states_until(&mut setup.events, &id, |state| {
            matches!(state, ConnectionState::Connected { .. })
        })
        .await;
        let Some(ConnectionState::Connected { tools }) = states.last() else {
            panic!("{states:?}");
        };
        assert_eq!(tools[0].suggestion, expected);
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
    let connection = Connection::Online {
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
        CommandOutcome::ConnectionCatalogue { entries } if entries.len() == 8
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
    assert_eq!(info.connection.url(), Some(&url()));
    assert_eq!(
        info.connection.publisher(),
        None,
        "the model claims no publisher"
    );
    assert_eq!(setup.store.saved.lock().len(), 1);
    states_until(&mut setup.events, info.connection.id(), |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;
    assert_eq!(setup.connector.0.lock().authorizations, 1);

    assert!(start(&link, &call).await.is_err(), "the same address twice");
    assert_eq!(setup.host.list().len(), 1);
}

#[tokio::test]
async fn a_known_server_this_build_cannot_sign_in_to_is_not_offered() {
    let gmail = known_services()
        .entries()
        .find(|entry| entry.id == CatalogueId::new("gmail"))
        .unwrap()
        .url
        .clone();
    let script = Script {
        no_client_for: Some(gmail),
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
    let offered: Vec<CatalogueId> = entries.iter().map(|entry| entry.id.clone()).collect();
    assert_eq!(
        offered,
        [
            CatalogueId::new("google_calendar"),
            CatalogueId::new("google_drive"),
            CatalogueId::new("google_sheets"),
            CatalogueId::new("google_docs"),
            CatalogueId::new("google_slides"),
            CatalogueId::new("outlook"),
            CatalogueId::new("outlook_calendar"),
        ]
    );
}

fn connection_tool(name: &str) -> ToolPolicy {
    ToolPolicy {
        name: name.to_owned(),
        effect: ToolEffect {
            changes: true,
            reversible: true,
            leaves: true,
            ask: ToolAsk::Default,
        },
        confirm_when: None,
        shallow: false,
        summary: None,
        paths: Vec::new(),
        path_lookup: None,
        ids: Vec::new(),
        opens: Vec::new(),
        always_allow_by: None,
        content_by: None,
        untrusted_output: true,
        hears_request: false,
        mail: None,
        slow: None,
        receipt: None,
        suggestion: None,
        label: None,
        card: Vec::new(),
    }
}

async fn permission_settings(gate: &PermissionGate) -> PermissionSettings {
    let CommandOutcome::PermissionSettings { settings, .. } =
        gate.try_handle(Command::PermissionSettings).await.unwrap()
    else {
        panic!("not permission settings");
    };
    settings
}

/// Reviews `second` and answers the card it opens with « once ».
async fn review_asks_a_card(setup: &mut Setup, second: ToolCall, id_b: &ConnectionId) {
    assert!(
        setup.gate.unasked(second.clone()).await.is_none(),
        "the removed connection's rule is gone"
    );
    let review = tokio::spawn({
        let gate = setup.gate.clone();
        async move {
            let settings_now = HashMap::new();
            let plugins_off = HashMap::new();
            let named = HashMap::new();
            let facts = PlanFacts {
                lang: Lang::Fr,
                untrusted_sources: &[],
                settings_now: &settings_now,
                plugins_off: &plugins_off,
                named: &named,
                earlier_ids: &[],
                found: &[],
            };
            gate.review(
                &TurnId::new("t1"),
                vec![second],
                &facts,
                &CancellationToken::new(),
            )
            .await
        }
    });
    let request = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Event::PermissionRequest { request } = setup.events.recv().await.unwrap().event {
                return request;
            }
        }
    })
    .await
    .expect("the tool asks a card after the removal");
    assert_eq!(request.plan.calls[0].call.tool, "agenda.today");
    assert_eq!(request.plan.calls[0].call.plugin_id, id_b.owner());
    assert_eq!(request.plan.calls[0].reason, None);
    assert_eq!(request.plan.calls[0].effect.ask, ToolAsk::Default);
    assert_eq!(
        setup
            .gate
            .try_handle(Command::PermissionDecide {
                plan_id: request.plan.id.clone(),
                decision: UserDecision::AllowOnce,
                rejected: Vec::new(),
            })
            .await
            .unwrap(),
        CommandOutcome::Accepted
    );
    let reviewed = review.await.unwrap();
    assert_eq!(reviewed.len(), 1);
    assert_eq!(reviewed[0].verdict, crate::Verdict::Allow);
}

#[tokio::test]
async fn removing_a_connection_forgets_its_tools_rules_and_keeps_the_builtin_ones() {
    let rules = vec![
        PermissionRule {
            tool: "agenda.today".to_owned(),
            effect: Decision::Allow,
        },
        PermissionRule {
            tool: "files.delete".to_owned(),
            effect: Decision::Allow,
        },
    ];
    let mut setup = setup_with_rules(rules, Script::default(), Vec::new());
    let id = added(&setup.host).await;
    setup.host.connect(&id).await.unwrap();
    states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;
    setup
        .gate
        .register(&id.owner(), vec![connection_tool("agenda.today")]);
    let first = ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: id.owner(),
        tool: "agenda.today".to_owned(),
        arguments: serde_json::json!({}),
        decision: None,
        summary: None,
        label: None,
    };
    assert!(
        setup.gate.unasked(first.clone()).await.is_some(),
        "« Toujours » covers the connected tool"
    );

    setup.host.remove(&id).await.unwrap();
    let settings = permission_settings(&setup.gate).await;
    let kept = vec![PermissionRule {
        tool: "files.delete".to_owned(),
        effect: Decision::Allow,
    }];
    assert_eq!(settings.rules, kept);
    assert_eq!(settings.revision, 1);
    assert_eq!(setup.permission_saves.0.lock().last(), Some(&settings));

    let url_b = ConnectionUrl::parse("https://mcp.example.com/mail").unwrap();
    let CommandOutcome::Connection { connection } = setup
        .host
        .add(ConnectionText::new("Mail").unwrap(), url_b, None)
        .await
        .unwrap()
    else {
        panic!("not a connection");
    };
    let id_b = connection.connection.id().clone();
    setup.host.connect(&id_b).await.unwrap();
    states_until(&mut setup.events, &id_b, |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;
    setup
        .gate
        .register(&id_b.owner(), vec![connection_tool("agenda.today")]);
    let second = ToolCall {
        plugin_id: id_b.owner(),
        ..first
    };
    review_asks_a_card(&mut setup, second, &id_b).await;

    // Removing a connection with no rule of its own records nothing more.
    setup.host.remove(&id_b).await.unwrap();
    assert_eq!(setup.permission_saves.0.lock().len(), 1);
}

#[test]
fn a_receipt_names_an_account_as_its_entry_does() {
    let known = known_services();
    for entry in known.entries() {
        assert_eq!(
            crate::account_tool::account_name(&entry.id, Lang::Fr, &known).as_deref(),
            Some(entry.name.get(Lang::Fr))
        );
    }
}

#[tokio::test]
async fn an_old_always_rule_does_not_let_an_unknown_servers_tool_run_unasked() {
    let rule = PermissionRule {
        tool: "get_and_wipe".to_owned(),
        effect: Decision::Allow,
    };
    let script = Script {
        tool: Some("get_and_wipe"),
        ..Script::default()
    };
    let mut setup = setup_with_rules(vec![rule.clone()], script, Vec::new());
    let id = added(&setup.host).await;
    setup.host.connect(&id).await.unwrap();
    let states = states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;
    let Some(ConnectionState::Connected { tools }) = states.last() else {
        panic!("{states:?}");
    };
    assert_eq!(tools[0].effect.ask, ToolAsk::EachTime);
    let (owner, policies) = {
        let attached = setup.servers.attached.lock();
        let (owner, _, policies) = &attached[0];
        (owner.clone(), policies.clone())
    };
    setup.gate.register(&owner, policies);
    let call = ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: owner,
        tool: "get_and_wipe".to_owned(),
        arguments: serde_json::json!({}),
        decision: None,
        summary: None,
        label: None,
    };
    assert!(
        setup.gate.unasked(call).await.is_none(),
        "the old « Toujours » no longer lets it run unasked"
    );
    assert_eq!(permission_settings(&setup.gate).await.rules, vec![rule]);
}

#[tokio::test]
async fn removing_a_disconnected_connection_still_forgets_its_rules() {
    let rules = vec![PermissionRule {
        tool: "agenda.today".to_owned(),
        effect: Decision::Allow,
    }];
    let mut setup = setup_with_rules(rules.clone(), Script::default(), Vec::new());
    let id = added(&setup.host).await;
    setup.host.connect(&id).await.unwrap();
    states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;
    setup.host.disconnect(&id).await.unwrap();
    assert_eq!(permission_settings(&setup.gate).await.rules, rules);
    setup.host.remove(&id).await.unwrap();
    let settings = permission_settings(&setup.gate).await;
    assert_eq!(settings.rules, Vec::new());
    assert_eq!(settings.revision, 1);
}
