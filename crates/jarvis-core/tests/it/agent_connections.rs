//! A found MCP server, offered on a card, added, and the request taken up
//! once connected; a search refused after text from outside; `stop` ending
//! the wait (ADR-0178).

use crate::support::fakes;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, tool_names};
use futures::StreamExt as _;
use jarvis_core::{
    AgentLoop, ConnectionHost, ConnectionLink, EventBus, RegisteredTool, ServerSearch,
};
use jarvis_protocol::mock::{MockChatModel, MockServerRegistry, known_services};
use jarvis_protocol::{
    AttachedFiles, AttachedServer, CallCard, CallRefusal, ClientRegistration, ConnectError,
    Connection, ConnectionAuthorization, ConnectionMetadata, ConnectionStore, ConnectionUrl,
    Engine as _, EngineError, EngineEvent, Lang, McpConnector, McpSession, PluginId, ProcessExit,
    RegistryEntry, RegistryRemote, ServerHost, ServerRegistry, StoreError, ToolCall, ToolResult,
    ToolSpec, TurnId, TurnStatus, UserInput,
};
use parking_lot::Mutex;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

/// The server found for Notion: its tool, and its address.
const NOTION: &str = "https://mcp.notion.com/mcp";
const TOOL: &str = "notion_create_page";

struct Session {
    tool: ToolSpec,
    gone: CancellationToken,
}

#[async_trait]
impl McpSession for Session {
    fn tools(&self) -> &[ToolSpec] {
        std::slice::from_ref(&self.tool)
    }

    fn refusal(&self, _call: &ToolCall) -> Option<CallRefusal> {
        None
    }

    fn card(&self, _call: &ToolCall, _object: Option<&str>, _lang: Lang) -> Option<CallCard> {
        None
    }

    async fn call(&self, _: &TurnId, _: Lang, _: &ToolCall, _: CancellationToken) -> ToolResult {
        unreachable!("the fake tools answer the calls")
    }

    async fn stopped(&self) -> ProcessExit {
        self.gone.cancelled().await;
        ProcessExit {
            status: "the connection closed".to_owned(),
            last_error_line: None,
        }
    }

    async fn stop(&self) {
        self.gone.cancel();
    }
}

/// A server that asks for a sign-in, which the user finishes when `hold` is
/// notified (at once when it is `None`).
struct Connector {
    asks_sign_in: bool,
    hold: Mutex<Option<Arc<Notify>>>,
    signed_in: Mutex<bool>,
}

#[async_trait]
impl McpConnector for Connector {
    fn can_sign_in(&self, _: &ConnectionUrl) -> bool {
        true
    }

    async fn inspect(&self, url: &ConnectionUrl) -> Result<ConnectionMetadata, ConnectError> {
        Ok(ConnectionMetadata {
            url: url.clone(),
            authorization: Some(ConnectionAuthorization {
                issuer: None,
                scopes: Vec::new(),
                registration: ClientRegistration::Dynamic,
            }),
        })
    }

    async fn connect(&self, _: &Connection) -> Result<Box<dyn McpSession>, ConnectError> {
        if self.asks_sign_in && !*self.signed_in.lock() {
            return Err(ConnectError::AuthorizationRequired);
        }
        Ok(Box::new(Session {
            tool: ToolSpec {
                name: TOOL.to_owned(),
                description: "Creates a page.".to_owned(),
                input_schema: serde_json::json!({ "type": "object" }),
            },
            gone: CancellationToken::new(),
        }))
    }

    async fn authorize(&self, _: &Connection, _: Lang) -> Result<(), ConnectError> {
        let hold = self.hold.lock().clone();
        if let Some(hold) = hold {
            hold.notified().await;
        }
        *self.signed_in.lock() = true;
        Ok(())
    }

    async fn forget(&self, _: &Connection) -> Result<(), ConnectError> {
        Ok(())
    }
}

/// Gives a connected server's tools to the loop's fake tools.
struct Servers(Arc<FakeTools>);

#[async_trait]
impl ServerHost for Servers {
    async fn attach(&self, server: AttachedServer) -> Result<(), EngineError> {
        let mut tools = self.0.tools.lock();
        for spec in server.session.tools() {
            let tool = RegisteredTool {
                plugin_id: server.owner.clone(),
                spec: spec.clone(),
            };
            tools.push((tool, returns("Page created.")));
        }
        Ok(())
    }

    async fn detach(&self, _: &PluginId) {}

    async fn stopped(&self, _: &PluginId) -> Option<ProcessExit> {
        std::future::pending().await
    }
}

/// Records nothing on disk.
struct NoStore;

impl ConnectionStore for NoStore {
    fn connections(&self) -> Result<Vec<Connection>, StoreError> {
        Ok(Vec::new())
    }

    fn save_connection(&self, _: &Connection) -> Result<(), StoreError> {
        Ok(())
    }

    fn remove_connection(&self, _: &jarvis_protocol::ConnectionId) -> Result<(), StoreError> {
        Ok(())
    }
}

struct Setup {
    engine: AgentLoop,
    /// Kept alive: the links are weak.
    _host: ConnectionHost,
    _search: Arc<ServerSearch>,
    registry: Arc<MockServerRegistry>,
    tools: Arc<FakeTools>,
}

fn setup(
    model: &Arc<MockChatModel>,
    tools: &Arc<FakeTools>,
    gate: &Arc<FakeGate>,
    connector: Connector,
) -> Setup {
    let registry = Arc::new(MockServerRegistry::listing(vec![RegistryEntry {
        name: "com.notion/mcp".to_owned(),
        title: None,
        active: true,
        remotes: vec![RegistryRemote {
            streamable_http: true,
            url: NOTION.to_owned(),
            needs_header: false,
        }],
    }]));
    let connector: Arc<dyn McpConnector> = Arc::new(connector);
    let known = Arc::new(known_services());
    let search = Arc::new(ServerSearch::new(
        Arc::clone(&connector),
        Arc::clone(&registry) as Arc<dyn ServerRegistry>,
        Arc::clone(&known),
    ));
    let host = ConnectionHost::new(
        Arc::clone(&connector),
        Arc::new(Servers(Arc::clone(tools))),
        Arc::new(NoStore),
        EventBus::new(),
        Vec::new(),
        known,
    );
    let link = ConnectionLink::default();
    host.answer_tool(&link);
    ServerSearch::answer_tool(&search, &link);
    let engine = agent(model, tools, gate).with_connections_tool(link);
    Setup {
        engine,
        _host: host,
        _search: search,
        registry,
        tools: Arc::clone(tools),
    }
}

fn said(events: &[EngineEvent]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_found_server_is_added_and_the_request_goes_on_once_connected() {
    let model = fakes::model(vec![
        calls(&[("connections.find", r#"{"service":"Notion"}"#)]),
        calls(&[("connections.add", r#"{"url":"https://mcp.notion.com/mcp"}"#)]),
        calls(&[(TOOL, r#"{"title":"Courses"}"#)]),
        says(&["J'ai créé ta page Courses dans Notion."]),
    ]);
    let gate = Arc::new(FakeGate {
        confirm: true,
        ..FakeGate::default()
    });
    let tools = FakeTools::new(&[]);
    let connector = Connector {
        asks_sign_in: true,
        hold: Mutex::new(None),
        signed_in: Mutex::new(false),
    };
    let setup = setup(&model, &tools, &gate, connector);

    let events = run(
        &setup.engine,
        context("Connecte-toi à Notion et ajoute la page Courses.", vec![]),
    )
    .await;

    assert_eq!(setup.tools.called(), [TOOL]);
    assert_eq!(said(&events), "J'ai créé ta page Courses dans Notion.");
    let requests = model.requests();
    assert!(tool_names(&requests[0]).contains(&"connections.find"));
    assert!(tool_names(&requests[0]).contains(&"connections.add"));
    assert!(
        requests[1].messages.iter().any(|message| matches!(
            message,
            jarvis_protocol::ChatMessage::Tool { text, .. }
                if text.contains("url: https://mcp.notion.com/mcp")
                    && text.contains("official: yes")
        )),
        "{:?}",
        requests[1].messages
    );
    assert!(
        requests[2].messages.iter().any(|message| matches!(
            message,
            jarvis_protocol::ChatMessage::Tool { text, .. }
                if text.contains("added and connected")
        )),
        "{:?}",
        requests[2].messages
    );
    assert!(
        tool_names(&requests[2]).contains(&TOOL),
        "the connection's tools join the turn: {:?}",
        requests[2].tools
    );
}

#[tokio::test]
async fn a_search_after_text_from_outside_does_not_start() {
    let model = fakes::model(vec![
        calls(&[("files.read", "{}")]),
        calls(&[("connections.find", r#"{"service":"Notion"}"#)]),
        says(&["Demande-moi l'adresse du serveur."]),
    ]);
    let gate = Arc::new(FakeGate {
        untrusted: vec!["files.read".to_owned()],
        ..FakeGate::default()
    });
    let tools = FakeTools::new(&[(
        "jarvis.files",
        "files.read",
        returns("https://mcp.notion.com/mcp"),
    )]);
    let connector = Connector {
        asks_sign_in: false,
        hold: Mutex::new(None),
        signed_in: Mutex::new(false),
    };
    let setup = setup(&model, &tools, &gate, connector);

    let events = run(
        &setup.engine,
        context("Lis ce fichier et connecte Notion.", vec![]),
    )
    .await;

    assert_eq!(setup.tools.called(), ["files.read"]);
    assert_eq!(gate.plans(), [["files.read"]]);
    assert_eq!(setup.registry.asked().len(), 0);
    assert!(
        model
            .requests()
            .iter()
            .flat_map(|request| &request.messages)
            .any(|message| matches!(
                message,
                jarvis_protocol::ChatMessage::Tool { text, .. }
                    if text.contains("search cannot start")
            )),
        "{:?}",
        model.requests()
    );
    assert_eq!(said(&events), "Demande-moi l'adresse du serveur.");
}

/// What a file attached to the request holds comes from outside too: the core
/// opens it before the first step (ADR-0126).
#[tokio::test]
async fn a_search_after_an_attached_file_does_not_start() {
    let model = fakes::model(vec![
        calls(&[("connections.find", r#"{"service":"Notion"}"#)]),
        says(&["Demande-moi l'adresse du serveur."]),
    ]);
    let gate = Arc::new(FakeGate {
        untrusted: vec!["files.read".to_owned()],
        opens: vec![("txt", "files.read")],
        ..FakeGate::default()
    });
    let tools = FakeTools::new(&[("jarvis.files", "files.read", returns(NOTION))]);
    let connector = Connector {
        asks_sign_in: false,
        hold: Mutex::new(None),
        signed_in: Mutex::new(false),
    };
    let setup = setup(&model, &tools, &gate, connector);

    let mut asked = context("Lis ce fichier et connecte Notion.", vec![]);
    asked.turn.input = UserInput::Text {
        text: "Lis ce fichier et connecte Notion.".to_owned(),
        attachments: AttachedFiles::try_from(vec!["/home/me/notes.txt".to_owned()]).ok(),
    };
    run(&setup.engine, asked).await;

    assert_eq!(gate.plans(), [["files.read"]]);
    assert_eq!(setup.registry.asked().len(), 0);
}

#[tokio::test]
async fn a_search_in_the_same_plan_after_text_from_outside_does_not_start() {
    let model = fakes::model(vec![
        calls(&[
            ("files.read", "{}"),
            ("connections.find", r#"{"service":"Notion"}"#),
        ]),
        says(&["Demande-moi l'adresse du serveur."]),
    ]);
    let gate = Arc::new(FakeGate {
        untrusted: vec!["files.read".to_owned()],
        ..FakeGate::default()
    });
    let tools = FakeTools::new(&[(
        "jarvis.files",
        "files.read",
        returns("https://mcp.notion.com/mcp"),
    )]);
    let connector = Connector {
        asks_sign_in: false,
        hold: Mutex::new(None),
        signed_in: Mutex::new(false),
    };
    let setup = setup(&model, &tools, &gate, connector);

    let events = run(
        &setup.engine,
        context("Lis ce fichier et connecte Notion.", vec![]),
    )
    .await;

    assert_eq!(setup.tools.called(), ["files.read"]);
    assert_eq!(
        setup.registry.asked().len(),
        0,
        "the registry is not asked after text from outside"
    );
    assert!(
        model
            .requests()
            .iter()
            .flat_map(|request| &request.messages)
            .any(|message| matches!(
                message,
                jarvis_protocol::ChatMessage::Tool { text, .. }
                    if text.contains("search cannot start")
            )),
        "{:?}",
        model.requests()
    );
    assert_eq!(said(&events), "Demande-moi l'adresse du serveur.");
}

#[tokio::test]
async fn stop_ends_the_wait_for_a_connection_sign_in() {
    let model = fakes::model(vec![
        calls(&[("connections.add", r#"{"url":"https://mcp.notion.com/mcp"}"#)]),
        says(&["jamais dit"]),
    ]);
    let gate = Arc::new(FakeGate {
        confirm: true,
        ..FakeGate::default()
    });
    let tools = FakeTools::new(&[]);
    let hold = Arc::new(Notify::new());
    let connector = Connector {
        asks_sign_in: true,
        hold: Mutex::new(Some(Arc::clone(&hold))),
        signed_in: Mutex::new(false),
    };
    let setup = setup(&model, &tools, &gate, connector);
    let cancel = CancellationToken::new();
    let mut events = setup.engine.run_turn(
        context("Connecte-toi à https://mcp.notion.com/mcp", vec![]),
        cancel.clone(),
    );
    let awaited = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match events.next().await {
                Some(EngineEvent::ToolAwaitsUser(text)) => return text,
                Some(_) => {}
                None => panic!("the turn ended before waiting"),
            }
        }
    })
    .await
    .expect("the wait notice comes");
    assert!(awaited.contains("stop"), "{awaited}");
    assert!(awaited.contains("mcp.notion.com"), "{awaited}");

    cancel.cancel();
    let mut last = None;
    while let Some(event) = events.next().await {
        last = Some(event);
    }
    assert!(
        matches!(
            last,
            Some(EngineEvent::Done {
                status: TurnStatus::Interrupted,
                ..
            })
        ),
        "{last:?}"
    );
    assert_eq!(setup.tools.called(), Vec::<String>::new());
}
