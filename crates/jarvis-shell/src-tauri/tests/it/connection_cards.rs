//! A Google server's session, as the connector opens it, on the permission
//! gate as the core builds it: what the real session refuses is refused, and
//! the card of a change says what it worded (ADR-0145, ADR-0146). The server
//! online and its sign-in are faked.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a failed unwrap is a failed test"
)]

#[path = "../../../../jarvis-plugins/tests/it/connection/fake.rs"]
#[expect(
    dead_code,
    reason = "the fake server of the connector's tests, of which this one uses a part"
)]
mod fake;

use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use fake::{Behaviour, Fake, MetadataReply};
use jarvis_core::{
    EventBus, ObjectReader, OwnFolders, PathLookup, PathResolver, PermissionGate, PlanFacts,
    PlanGate, ToolExecutor, ToolRegistry, Verdict,
};
use jarvis_plugins::{Browser, HttpConnector, RegisteredClient, StdioLauncher, google_servers};
use jarvis_protocol::{
    Command, Connection, ConnectionId, ConnectionSecret, ConnectionText, ConnectionUrl,
    ConnectionVault, Event, Lang, McpConnector, McpSession, PermissionSettings, PermissionStore,
    StoreError, ToolAsk, ToolCall, ToolCallId, ToolEffect, ToolPolicy, TurnId, UserDecision,
};
use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

/// A vault in memory.
#[derive(Default)]
struct MemoryVault(Mutex<HashMap<(ConnectionId, ConnectionSecret), String>>);

impl ConnectionVault for MemoryVault {
    fn load(
        &self,
        id: &ConnectionId,
        secret: &ConnectionSecret,
    ) -> Result<Option<String>, StoreError> {
        Ok(self.0.lock().get(&(id.clone(), secret.clone())).cloned())
    }

    fn save(
        &self,
        id: &ConnectionId,
        secret: &ConnectionSecret,
        value: &str,
    ) -> Result<(), StoreError> {
        self.0
            .lock()
            .insert((id.clone(), secret.clone()), value.to_owned());
        Ok(())
    }

    fn clear(&self, id: &ConnectionId, secret: &ConnectionSecret) -> Result<(), StoreError> {
        self.0.lock().remove(&(id.clone(), secret.clone()));
        Ok(())
    }
}

/// A browser whose user says yes: it follows the sign-in page's redirect.
struct FollowingBrowser;

impl Browser for FollowingBrowser {
    fn open(&self, url: &str) -> Result<(), String> {
        let url = url.to_owned();
        tokio::spawn(async move {
            reqwest::get(url).await.expect("the sign-in is followed");
        });
        Ok(())
    }
}

/// Every path is as written: no call here names one.
#[derive(Debug)]
struct Paths;

impl PathResolver for Paths {
    fn canonicalize(&self, path: &str, _lookup: PathLookup) -> io::Result<String> {
        Ok(path.to_owned())
    }

    fn holds_entries(&self, _path: &str) -> io::Result<bool> {
        Ok(false)
    }
}

/// Keeps nothing.
#[derive(Debug)]
struct Unsaved;

impl PermissionStore for Unsaved {
    fn save(&self, _settings: &PermissionSettings) -> Result<(), StoreError> {
        Ok(())
    }
}

/// The session of the Google server at `host`, the fake standing for it.
async fn session(host: &str, behaviour: Behaviour) -> (Fake, Connection, Box<dyn McpSession>) {
    let fake = Fake::start(Behaviour {
        registers_none: true,
        ..behaviour
    })
    .await;
    let connection = Connection::Online {
        id: ConnectionId::new("google-1"),
        name: ConnectionText::new("Google").unwrap(),
        url: ConnectionUrl::parse(&fake.mcp()).unwrap(),
        publisher: None,
    };
    let mut server = google_servers()
        .into_iter()
        .find(|server| server.origin.host_str() == Some(host))
        .expect("a Google server");
    server.origin = fake.base.parse().unwrap();
    server.client = Some(RegisteredClient {
        id: fake::CLIENT_ID.to_owned(),
        secret: fake::CLIENT_SECRET.to_owned(),
    });
    let connector =
        HttpConnector::new(Arc::new(MemoryVault::default()), Arc::new(FollowingBrowser))
            .with_registered(vec![server]);
    connector.authorize(&connection, Lang::Fr).await.unwrap();
    let Ok(session) = connector.connect(&connection).await else {
        panic!("the fake refuses the connection");
    };
    (fake, connection, session)
}

fn tool(name: &str) -> Value {
    json!({ "name": name, "description": "a tool", "inputSchema": { "type": "object" } })
}

/// A change that asks a card.
fn policy(name: &str) -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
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
        label: None,
        paths: Vec::new(),
        path_lookup: None,
        always_allow_by: None,
        content_by: None,
        untrusted_output: true,
        hears_request: false,
        mail: None,
        opens: Vec::new(),
        slow: None,
        receipt: None,
        suggestion: None,
        card: Vec::new(),
    }
}

/// The gate on a registry holding `session`, under `connection`'s owner.
async fn gate(
    bus: EventBus,
    connection: &Connection,
    session: Box<dyn McpSession>,
) -> PermissionGate {
    let registry = Arc::new(ToolRegistry::new(Arc::new(StdioLauncher)));
    let owner = connection.id().owner();
    let policies = session
        .tools()
        .iter()
        .map(|spec| policy(&spec.name))
        .collect();
    let gate = PermissionGate::new(
        bus,
        Arc::new(Paths),
        Arc::new(Unsaved),
        OwnFolders {
            data: "/data/jarvis",
            models: "/data/jarvis/models",
            installation: &["/apps/jarvis"],
        },
        PermissionSettings {
            revision: 0,
            rules: Vec::new(),
            protected_folders: Vec::new(),
            forbidden_folders: Vec::new(),
            folder_deletion: false,
        },
        Arc::new(jarvis_plugins::known_services()),
    )
    .unwrap()
    .with_objects(Arc::clone(&registry) as Arc<dyn ObjectReader>);
    gate.register(&owner, policies);
    ToolExecutor::attach(registry.as_ref(), &owner, session)
        .await
        .unwrap();
    gate
}

/// The verdict of one call, the card's sentence and block when one showed, to
/// which the user says yes.
async fn reviewed(
    host: &str,
    behaviour: Behaviour,
    tool: &str,
    arguments: Value,
) -> (Verdict, Option<(String, Option<String>)>) {
    let (_fake, connection, session) = session(host, behaviour).await;
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let gate = gate(bus, &connection, session).await;
    let call = ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: connection.id().owner(),
        tool: tool.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    };
    let reviewing = gate.clone();
    let mut review = tokio::spawn(async move {
        let empty = HashMap::new();
        let facts = PlanFacts {
            lang: Lang::Fr,
            untrusted_sources: &[],
            settings_now: &HashMap::new(),
            plugins_off: &HashMap::new(),
            named: &empty,
            earlier_ids: &[],
            found: &[],
        };
        reviewing
            .review(
                &TurnId::new("t1"),
                vec![call],
                &facts,
                &CancellationToken::new(),
            )
            .await
    });
    let mut card = None;
    let verdicts = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            tokio::select! {
                biased;
                event = events.recv() => {
                    let Event::PermissionRequest { request } = event.unwrap().event else {
                        continue;
                    };
                    let step = &request.plan.calls[0];
                    card = Some((step.summary.clone(), step.value.clone()));
                    gate.try_handle(Command::PermissionDecide {
                        plan_id: request.plan.id.clone(),
                        decision: UserDecision::AllowOnce,
                        rejected: Vec::new(),
                    })
                    .await
                    .unwrap();
                }
                done = &mut review => return done.unwrap(),
            }
        }
    })
    .await
    .expect("no verdict");
    let verdict = verdicts.into_iter().next().expect("one verdict").verdict;
    (verdict, card)
}

#[tokio::test]
async fn a_drive_change_card_says_what_its_session_worded() {
    let behaviour = Behaviour {
        tools: vec![tool("get_file_metadata"), tool("trash_file")],
        metadata: MetadataReply::Structured(json!({ "title": "Contrat.pdf" })),
        ..Behaviour::default()
    };
    let (verdict, card) = reviewed(
        "drivemcp.googleapis.com",
        behaviour,
        "trash_file",
        json!({ "fileId": "raw-id" }),
    )
    .await;
    assert_eq!(verdict, Verdict::Allow);
    let title = "Mettre « Contrat.pdf » à la corbeille".to_owned();
    assert_eq!(card, Some((title, None)));
}

#[tokio::test]
async fn a_formula_its_session_refuses_asks_no_card() {
    let behaviour = Behaviour {
        tools: vec![tool("get_spreadsheet"), tool("update_values")],
        ..Behaviour::default()
    };
    let (verdict, card) = reviewed(
        "sheetsmcp.googleapis.com",
        behaviour,
        "update_values",
        json!({ "spreadsheetId": "s1", "range": "A1", "values": [["=1+1"]] }),
    )
    .await;
    let Verdict::Refuse { reason } = verdict else {
        panic!("{verdict:?}");
    };
    assert!(reason.contains("update_formulas"), "{reason}");
    assert_eq!(card, None);
}
