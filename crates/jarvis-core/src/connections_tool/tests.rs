use jarvis_protocol::{
    ConnectionSearch, ConnectionState, ConnectionText, ConnectionUrl, FoundServer, PluginId,
    ServerOrigin, ToolCallId, TurnId,
};
use parking_lot::Mutex;

use super::{
    Arc, CONNECTIONS_ADD, CONNECTIONS_FIND, CORE_PLUGIN, CancellationToken, CatalogueId,
    ConnectionControl, ConnectionFinder, ConnectionLink, Decision, KnownConnection, Lang,
    LinkableAccount, Linking, Proposed, ToolCall, Value, async_trait, check, is_add, is_find, json,
    run_find, start, watch,
};

fn call(arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(CORE_PLUGIN),
        tool: CONNECTIONS_ADD.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

fn find(arguments: Value) -> ToolCall {
    ToolCall {
        tool: CONNECTIONS_FIND.to_owned(),
        ..call(arguments)
    }
}

fn gmail() -> Value {
    json!({ "url": "https://gmailmcp.googleapis.com/mcp/v1" })
}

/// Records what it is asked to add.
#[derive(Default)]
struct Recorder(
    Mutex<Vec<Proposed>>,
    Mutex<Vec<watch::Sender<ConnectionState>>>,
);

#[async_trait]
impl ConnectionControl for Recorder {
    fn known(&self) -> Vec<KnownConnection> {
        Vec::new()
    }

    fn linkable(&self) -> Vec<LinkableAccount> {
        Vec::new()
    }

    async fn link(self: Arc<Self>, _account: CatalogueId) -> Result<Linking, String> {
        Err("not linked in these tests".to_owned())
    }

    async fn add_proposed(self: Arc<Self>, proposed: Proposed) -> Result<Linking, String> {
        let name = proposed.name.clone();
        self.0.lock().push(proposed);
        let (sender, state) = watch::channel(ConnectionState::Connected { tools: Vec::new() });
        self.1.lock().push(sender);
        Ok(Linking { name, state })
    }
}

fn bound(recorder: &Arc<Recorder>) -> ConnectionLink {
    let link = ConnectionLink::default();
    let control: Arc<dyn ConnectionControl> = Arc::clone(recorder) as _;
    link.bind(Arc::downgrade(&control));
    link
}

/// Starts and follows an allowed `connections.add` to its end.
async fn added(link: &ConnectionLink, call: &ToolCall) -> Result<String, String> {
    start(link, call).await?.ended().await
}

/// A search that always gives `result`, and records the services asked.
struct Finder {
    result: ConnectionSearch,
    asked: Mutex<Vec<String>>,
}

#[async_trait]
impl ConnectionFinder for Finder {
    async fn search_service(
        &self,
        service: &ConnectionText,
        _cancel: &CancellationToken,
    ) -> ConnectionSearch {
        self.asked.lock().push(service.to_string());
        self.result.clone()
    }
}

fn bound_finder(finder: &Arc<Finder>) -> ConnectionLink {
    let link = ConnectionLink::default();
    let finder: Arc<dyn ConnectionFinder> = Arc::clone(finder) as _;
    link.bind_finder(Arc::downgrade(&finder));
    link
}

#[test]
fn reads_an_address_online_named_after_its_host() {
    assert_eq!(check(&call(gmail())), Ok(()));
    let proposed = Proposed::read(&gmail()).expect("readable");
    assert_eq!(proposed.name.as_str(), "gmailmcp.googleapis.com");
    assert_eq!(
        proposed.url.as_str(),
        "https://gmailmcp.googleapis.com/mcp/v1"
    );
}

#[test]
fn a_program_to_run_is_never_a_connection_the_model_adds() {
    for url in [
        "npx -y @modelcontextprotocol/server-filesystem C:\\",
        "C:\\Tools\\server.exe",
        "file:///C:/Tools/server.exe",
        "stdio://server",
        "http://example.com/mcp",
    ] {
        let arguments = json!({ "url": url });
        assert!(check(&call(arguments)).is_err(), "{url}");
    }
}

#[test]
fn the_arguments_name_no_permission_and_nothing_else() {
    for arguments in [
        json!({}),
        json!({ "url": "https://mcp.example.com/mcp", "name": "Exemple" }),
        json!({ "url": "https://mcp.example.com/mcp", "permission": "allow" }),
        json!({ "url": "https://mcp.example.com/mcp", "tools": { "send": "always" } }),
        json!({ "url": "https://mcp.example.com/mcp", "publisher": "Google" }),
    ] {
        assert!(check(&call(arguments.clone())).is_err(), "{arguments}");
    }
}

#[test]
fn find_takes_a_service_identifier_and_nothing_else() {
    assert_eq!(check(&find(json!({ "service": "Notion" }))), Ok(()));
    for arguments in [
        json!({}),
        json!({ "service": "" }),
        json!({ "service": "Notion", "url": "https://mcp.notion.com/mcp" }),
        json!({ "service": "a".repeat(81) }),
    ] {
        assert!(check(&find(arguments.clone())).is_err(), "{arguments}");
    }
}

#[test]
fn another_plugins_tool_of_the_same_name_is_not_the_cores() {
    let mut other = call(json!({}));
    other.plugin_id = PluginId::new("jarvis.mail");
    assert!(!is_add(&other));
    assert_eq!(check(&other), Ok(()));
    let mut other_find = find(json!({ "service": "Notion" }));
    other_find.plugin_id = PluginId::new("jarvis.mail");
    assert!(!is_find(&other_find));
    assert_eq!(check(&other_find), Ok(()));
}

#[test]
fn the_card_names_the_host_and_what_it_reaches() {
    let proposed =
        Proposed::read(&json!({ "url": "https://mcp.example.com:8443/mcp" })).expect("readable");
    assert_eq!(
        proposed.card(Lang::Fr),
        "Ajouter la connexion mcp.example.com. Elle pourra lire et modifier ce à quoi ton compte \
         lui donne accès."
    );
    assert_eq!(
        proposed.card(Lang::En),
        "Add the mcp.example.com connection. It can read and change what your account gives it \
         access to."
    );
}

#[test]
fn the_tools_are_offered_only_once_something_answers_them() {
    let empty = ConnectionLink::default();
    assert!(!empty.offers_tool());
    assert!(!empty.offers_find());
    let recorder = Arc::new(Recorder::default());
    let bound = bound(&recorder);
    assert!(bound.offers_tool());
    assert!(!bound.offers_find());
    let finder = Arc::new(Finder {
        result: ConnectionSearch::NotFound,
        asked: Mutex::new(Vec::new()),
    });
    let found = bound_finder(&finder);
    assert!(!found.offers_tool());
    assert!(found.offers_find());
}

#[tokio::test]
async fn a_connection_confirmed_on_its_card_is_added_and_followed() {
    let recorder = Arc::new(Recorder::default());
    let link = bound(&recorder);
    let mut asked = call(gmail());
    asked.decision = Some(Decision::Ask);
    let said = added(&link, &asked).await.expect("added");
    assert!(said.contains("gmailmcp.googleapis.com"), "{said}");
    assert!(said.contains("connected"), "{said}");
    let added = recorder.0.lock().clone();
    assert_eq!(added, [Proposed::read(&gmail()).expect("readable")]);
}

#[tokio::test]
async fn a_connection_the_gate_did_not_ask_is_never_added() {
    let recorder = Arc::new(Recorder::default());
    let link = bound(&recorder);
    for decision in [None, Some(Decision::Allow)] {
        let mut unasked = call(gmail());
        unasked.decision = decision;
        assert!(added(&link, &unasked).await.is_err(), "{decision:?}");
    }
    assert!(recorder.0.lock().is_empty());
}

#[tokio::test]
async fn a_search_gives_the_server_and_keeps_it_for_the_turn() {
    let server = FoundServer {
        url: ConnectionUrl::parse("https://mcp.notion.com/mcp").expect("a url"),
        publisher: "notion.com".to_owned(),
        origin: ServerOrigin::Registry,
        official: true,
    };
    let finder = Arc::new(Finder {
        result: ConnectionSearch::Found {
            servers: vec![server.clone()],
        },
        asked: Mutex::new(Vec::new()),
    });
    let link = bound_finder(&finder);
    let turn = TurnId::new("t1");
    let said = run_find(
        &link,
        &turn,
        &find(json!({ "service": "Notion" })),
        &CancellationToken::new(),
    )
    .await
    .expect("found");
    assert!(said.contains("service: Notion"), "{said}");
    assert!(said.contains("url: https://mcp.notion.com/mcp"), "{said}");
    assert!(said.contains("publisher: notion.com"), "{said}");
    assert!(said.contains("official: yes"), "{said}");
    assert_eq!(finder.asked.lock().as_slice(), ["Notion"]);
    let cards = link.found(&turn);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].service.as_str(), "Notion");
    assert_eq!(cards[0].server, server);
    link.forget_found(&turn);
    assert_eq!(link.found(&turn).len(), 0);
}

struct KnownFinder;

#[async_trait]
impl ConnectionFinder for KnownFinder {
    async fn search_service(
        &self,
        _service: &ConnectionText,
        _cancel: &CancellationToken,
    ) -> ConnectionSearch {
        ConnectionSearch::NotFound
    }

    fn known_service_ids(&self) -> Vec<String> {
        vec!["gmail".to_owned(), "google_calendar".to_owned()]
    }
}

#[tokio::test]
async fn an_unknown_service_is_answered_with_the_known_identifiers() {
    let link = ConnectionLink::default();
    let finder: Arc<dyn ConnectionFinder> = Arc::new(KnownFinder);
    link.bind_finder(Arc::downgrade(&finder));
    let said = run_find(
        &link,
        &TurnId::new("t1"),
        &find(json!({ "service": "unknown" })),
        &CancellationToken::new(),
    )
    .await
    .expect("an answer");
    assert_eq!(
        serde_json::from_str::<Value>(&said).expect("fields"),
        json!({
            "service": "unknown",
            "reason": "no reliable server was found",
            "missing": "server address",
            "knownServices": ["gmail", "google_calendar"],
        })
    );
}

#[tokio::test]
async fn nothing_found_or_an_unreachable_registry_misses_the_address() {
    for (result, expected) in [
        (ConnectionSearch::NotFound, "no reliable server was found"),
        (
            ConnectionSearch::RegistryUnreachable,
            "the MCP registry could not be read",
        ),
    ] {
        let finder = Arc::new(Finder {
            result,
            asked: Mutex::new(Vec::new()),
        });
        let link = bound_finder(&finder);
        let turn = TurnId::new("t1");
        let said = run_find(
            &link,
            &turn,
            &find(json!({ "service": "Notion" })),
            &CancellationToken::new(),
        )
        .await
        .expect("an answer");
        assert_eq!(
            serde_json::from_str::<Value>(&said).expect("fields"),
            json!({ "service": "Notion", "reason": expected, "missing": "server address" })
        );
        assert_eq!(link.found(&turn).len(), 0);
    }
}
