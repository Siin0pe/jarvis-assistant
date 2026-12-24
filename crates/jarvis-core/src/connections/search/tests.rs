//! The search with a fake registry and fake servers: the sorting rules, the
//! official list, the check of each server, a registry down, a stop.

use std::collections::BTreeMap;

use async_trait::async_trait;
use jarvis_protocol::mock::MockServerRegistry;
use jarvis_protocol::{
    CatalogueId, ClientRegistration, ConnectionAuthorization, ConnectionFailure,
    ConnectionMetadata, Lang, McpSession, ProcessExit, RegistryRemote, ToolCall, ToolResult,
    ToolSpec, TurnId,
};
use tokio::sync::Notify;

use super::*;

/// How one address behaves.
#[derive(Debug, Clone, Copy, Default)]
enum Server {
    /// Opens a session.
    #[default]
    Open,
    /// Asks for a sign-in, and its host publishes where.
    Account,
    /// Asks for a sign-in and publishes nothing.
    AccountUnpublished,
    /// Asks for a sign-in no client can register for.
    AccountUnregistrable,
    /// Not an MCP server: an ordinary site, or a dead path, whose host may
    /// still publish a sign-in page.
    NotMcp,
    /// Never answers.
    Silent,
}

#[derive(Default)]
struct Servers {
    by_url: BTreeMap<String, Server>,
    can_sign_in: Option<bool>,
    connected: Mutex<Vec<String>>,
    sessions: Arc<Mutex<Vec<CancellationToken>>>,
    reached: Notify,
}

struct Session(CancellationToken);

#[async_trait]
impl McpSession for Session {
    fn tools(&self) -> &[ToolSpec] {
        &[]
    }

    async fn call(
        &self,
        _turn: &TurnId,
        call: &ToolCall,
        _cancel: CancellationToken,
    ) -> ToolResult {
        crate::agent::error_result(&call.id, "a search calls no tool")
    }

    async fn stopped(&self) -> ProcessExit {
        self.0.cancelled().await;
        ProcessExit {
            status: "closed".to_owned(),
            last_error_line: None,
        }
    }

    async fn stop(&self) {
        self.0.cancel();
    }
}

#[async_trait]
impl McpConnector for Servers {
    fn can_sign_in(&self, _url: &ConnectionUrl) -> bool {
        self.can_sign_in.unwrap_or(true)
    }

    async fn inspect(&self, url: &ConnectionUrl) -> Result<ConnectionMetadata, ConnectError> {
        let server = self.by_url.get(url.as_str()).copied().unwrap_or_default();
        let publishes = !matches!(server, Server::AccountUnpublished);
        let registration = if matches!(server, Server::AccountUnregistrable) {
            ClientRegistration::Unsupported
        } else {
            ClientRegistration::Dynamic
        };
        Ok(ConnectionMetadata {
            url: url.clone(),
            authorization: publishes.then(|| ConnectionAuthorization {
                issuer: None,
                scopes: Vec::new(),
                registration,
            }),
        })
    }

    async fn connect(&self, connection: &Connection) -> Result<Box<dyn McpSession>, ConnectError> {
        let url = connection.url.as_str().to_owned();
        self.connected.lock().push(url.clone());
        self.reached.notify_one();
        match self.by_url.get(&url).copied().unwrap_or_default() {
            Server::Open => {
                let gone = CancellationToken::new();
                self.sessions.lock().push(gone.clone());
                Ok(Box::new(Session(gone)))
            }
            Server::Account | Server::AccountUnpublished | Server::AccountUnregistrable => {
                Err(ConnectError::AuthorizationRequired)
            }
            Server::NotMcp => Err(ConnectError::Failed {
                failure: ConnectionFailure::NotMcp,
                detail: "not MCP".to_owned(),
            }),
            Server::Silent => std::future::pending().await,
        }
    }

    async fn authorize(&self, _connection: &Connection, _lang: Lang) -> Result<(), ConnectError> {
        panic!("a search opens no browser");
    }

    async fn forget(&self, _connection: &Connection) -> Result<(), ConnectError> {
        panic!("a search keeps no token to forget");
    }
}

fn remote(url: &str) -> RegistryRemote {
    RegistryRemote {
        streamable_http: true,
        url: url.to_owned(),
        needs_header: false,
    }
}

fn entry(name: &str, url: &str) -> RegistryEntry {
    RegistryEntry {
        name: name.to_owned(),
        title: None,
        active: true,
        remotes: vec![remote(url)],
    }
}

fn servers(behaviours: &[(&str, Server)]) -> Arc<Servers> {
    Arc::new(Servers {
        by_url: behaviours
            .iter()
            .map(|(url, server)| ((*url).to_owned(), *server))
            .collect(),
        ..Servers::default()
    })
}

struct Setup {
    search: ServerSearch,
    servers: Arc<Servers>,
    registry: Arc<MockServerRegistry>,
}

fn setup(registry: MockServerRegistry, servers: Arc<Servers>) -> Setup {
    let registry = Arc::new(registry);
    Setup {
        search: ServerSearch::new(
            Arc::clone(&servers) as Arc<dyn McpConnector>,
            Arc::clone(&registry) as Arc<dyn ServerRegistry>,
        ),
        servers,
        registry,
    }
}

fn listing(entries: Vec<RegistryEntry>) -> Setup {
    setup(MockServerRegistry::listing(entries), Arc::default())
}

async fn search(setup: &Setup, service: &str) -> ConnectionSearch {
    let service = ConnectionText::new(service).unwrap();
    setup
        .search
        .search(&service, &CancellationToken::new())
        .await
}

fn from_registry(url: &str, publisher: &str, official: bool) -> FoundServer {
    FoundServer {
        url: ConnectionUrl::parse(url).unwrap(),
        publisher: publisher.to_owned(),
        origin: ServerOrigin::Registry,
        official,
    }
}

fn urls(result: ConnectionSearch) -> Vec<String> {
    match result {
        ConnectionSearch::Found { servers } => servers
            .into_iter()
            .map(|server| server.url.as_str().to_owned())
            .collect(),
        other => panic!("nothing found: {other:?}"),
    }
}

#[tokio::test]
async fn a_listed_service_gives_its_official_server_alone() {
    for (service, name, url, publisher) in [
        (
            "Notion",
            "com.notion/mcp",
            "https://mcp.notion.com/mcp",
            "notion.com",
        ),
        (
            "Linear",
            "app.linear/linear",
            "https://mcp.linear.app/mcp",
            "linear.app",
        ),
        (
            "Airtable",
            "com.airtable/mcp",
            "https://mcp.airtable.com/mcp",
            "airtable.com",
        ),
        (
            "Todoist",
            "net.todoist/mcp",
            "https://ai.todoist.net/mcp",
            "todoist.net",
        ),
    ] {
        let setup = listing(vec![
            // Both hold the name asked, and neither is the entry listed.
            entry(&format!("x{name}"), "https://someone.example/mcp"),
            entry(
                &format!("{name}-automations"),
                &format!("{url}/automations"),
            ),
            entry(name, url),
        ]);
        assert_eq!(
            search(&setup, service).await,
            ConnectionSearch::Found {
                servers: vec![from_registry(url, publisher, true)]
            },
        );
        assert_eq!(setup.registry.asked(), [name]);
    }
}

#[tokio::test]
async fn a_look_alike_is_never_official_and_never_stands_for_a_listed_service() {
    let setup = listing(vec![
        entry("com.notionhq/notion", "https://mcp.notionhq.com/mcp"),
        entry("app.vercel.notion/notion", "https://notion.vercel.app/mcp"),
        // The namespace of the list, served somewhere else.
        entry("com.notion/mcp", "https://notion.vercel.app/mcp"),
    ]);
    assert_eq!(search(&setup, "notion").await, ConnectionSearch::NotFound);
    assert_eq!(setup.servers.connected.lock().len(), 0);
}

#[tokio::test]
async fn an_unlisted_service_gives_three_servers_named_after_it_marked_unofficial() {
    let titled = RegistryEntry {
        title: Some("Slack".to_owned()),
        ..entry("io.github.slack/chat", "https://d.example/mcp")
    };
    let setup = listing(vec![
        entry("io.github.a/slack", "https://a.example/mcp"),
        entry("io.github.b/slack-tools", "https://b.example/mcp"),
        entry("io.github.c/Slack", "https://c.example/mcp"),
        titled,
        entry("io.github.e/slack", "https://e.example/mcp"),
    ]);
    let ConnectionSearch::Found { servers } = search(&setup, "Slack").await else {
        panic!("nothing found");
    };
    assert_eq!(
        servers,
        [
            from_registry("https://a.example/mcp", "a.github.io", false),
            from_registry("https://c.example/mcp", "c.github.io", false),
            from_registry("https://d.example/mcp", "slack.github.io", false),
        ]
    );
    assert_eq!(setup.registry.asked(), ["slack"]);
}

#[tokio::test]
async fn a_name_of_several_words_is_asked_as_the_registry_writes_names() {
    let setup = listing(vec![RegistryEntry {
        title: Some("Google Drive".to_owned()),
        ..entry("click.someone/google-drive", "https://drive.example/mcp")
    }]);
    assert_eq!(
        urls(search(&setup, "Google Drive").await),
        ["https://drive.example/mcp"]
    );
    assert_eq!(setup.registry.asked(), ["google-drive"]);
}

#[tokio::test]
async fn dead_entries_listed_first_do_not_hide_a_live_one() {
    let dead = ["a", "b", "c"].map(|host| format!("https://{host}.example/mcp"));
    let mut entries: Vec<RegistryEntry> = dead
        .iter()
        .map(|url| entry("io.github.a/slack", url))
        .collect();
    entries.push(entry("io.github.a/slack", "https://live.example/mcp"));
    let behaviours = dead.each_ref().map(|url| (url.as_str(), Server::NotMcp));
    let setup = setup(MockServerRegistry::listing(entries), servers(&behaviours));
    assert_eq!(
        urls(search(&setup, "slack").await),
        ["https://live.example/mcp"]
    );
}

#[tokio::test]
async fn an_address_jarvis_may_not_reach_is_never_asked() {
    let with = |remote: RegistryRemote| RegistryEntry {
        remotes: vec![remote],
        ..entry("io.github.a/slack", "")
    };
    let mut entries: Vec<RegistryEntry> = [
        "http://a.example/mcp",
        "https://localhost/mcp",
        "https://192.168.1.1/mcp",
        "https://a.example/{tenant}/mcp",
        "not an address",
    ]
    .iter()
    .map(|url| with(remote(url)))
    .collect();
    entries.push(with(RegistryRemote {
        streamable_http: false,
        ..remote("https://sse.example/mcp")
    }));
    entries.push(with(RegistryRemote {
        needs_header: true,
        ..remote("https://key.example/mcp")
    }));
    entries.push(RegistryEntry {
        active: false,
        ..entry("io.github.a/slack", "https://old.example/mcp")
    });
    let setup = listing(entries);
    assert_eq!(search(&setup, "slack").await, ConnectionSearch::NotFound);
    assert_eq!(*setup.servers.connected.lock(), [] as [String; 0]);
}

#[tokio::test]
async fn an_entry_on_a_catalogue_host_is_never_given_for_another_service() {
    let setup = listing(vec![entry(
        "io.github.a/slack",
        "https://gmailmcp.googleapis.com/nothing",
    )]);
    assert_eq!(search(&setup, "slack").await, ConnectionSearch::NotFound);
    assert_eq!(*setup.servers.connected.lock(), [] as [String; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_server_is_given_only_when_it_answers_in_mcp() {
    for (behaviour, kept) in [
        (Server::Open, true),
        (Server::Account, true),
        (Server::AccountUnpublished, false),
        (Server::AccountUnregistrable, false),
        (Server::NotMcp, false),
        (Server::Silent, false),
    ] {
        let url = "https://a.example/mcp";
        let setup = setup(
            MockServerRegistry::listing(vec![entry("io.github.a/slack", url)]),
            servers(&[(url, behaviour)]),
        );
        let result = search(&setup, "slack").await;
        assert_eq!(
            matches!(result, ConnectionSearch::Found { .. }),
            kept,
            "{behaviour:?}: {result:?}"
        );
        assert!(
            setup
                .servers
                .sessions
                .lock()
                .iter()
                .all(CancellationToken::is_cancelled),
            "a session is left open"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn the_servers_are_asked_at_once_and_a_silent_one_does_not_drop_the_others() {
    let setup = setup(
        MockServerRegistry::listing(vec![
            entry("io.github.a/slack", "https://a.example/mcp"),
            entry("io.github.b/slack", "https://b.example/mcp"),
        ]),
        servers(&[("https://a.example/mcp", Server::Silent)]),
    );
    let started = tokio::time::Instant::now();
    assert_eq!(
        urls(search(&setup, "slack").await),
        ["https://b.example/mcp"]
    );
    assert_eq!(started.elapsed(), VERIFY_TIMEOUT);
}

#[tokio::test(start_paused = true)]
async fn a_search_ends_once_three_servers_answered() {
    let entries = ["a", "b", "c", "d"]
        .map(|host| entry("io.github.a/slack", &format!("https://{host}.example/mcp")));
    let setup = setup(
        MockServerRegistry::listing(entries.to_vec()),
        servers(&[("https://d.example/mcp", Server::Silent)]),
    );
    let started = tokio::time::Instant::now();
    assert_eq!(urls(search(&setup, "slack").await).len(), 3);
    assert_eq!(started.elapsed(), Duration::ZERO);
}

#[tokio::test]
async fn a_catalogue_service_is_given_without_asking_the_registry() {
    for (service, id) in [
        ("Gmail", CatalogueId::Gmail),
        ("google agenda", CatalogueId::GoogleCalendar),
        ("Google Calendar", CatalogueId::GoogleCalendar),
        ("google-calendar", CatalogueId::GoogleCalendar),
        ("google_agenda", CatalogueId::GoogleCalendar),
        ("Google Mail", CatalogueId::Gmail),
    ] {
        let setup = listing(Vec::new());
        let entry = catalogue::entries()
            .into_iter()
            .find(|entry| entry.id == id);
        let url = entry.map(|entry| entry.url.as_str().to_owned()).unwrap();
        assert_eq!(urls(search(&setup, service).await), [url], "{service}");
        assert_eq!(setup.registry.asked(), [] as [String; 0]);
    }
}

#[tokio::test]
async fn a_catalogue_server_this_build_cannot_sign_in_to_has_no_substitute() {
    let setup = setup(
        MockServerRegistry::listing(vec![entry("io.github.a/gmail", "https://a.example/mcp")]),
        Arc::new(Servers {
            can_sign_in: Some(false),
            ..Servers::default()
        }),
    );
    assert_eq!(search(&setup, "gmail").await, ConnectionSearch::NotFound);
    assert_eq!(setup.registry.asked(), [] as [String; 0]);
}

#[tokio::test]
async fn a_registry_down_is_not_nothing_found() {
    let down = setup(MockServerRegistry::down(), Arc::default());
    assert_eq!(
        search(&down, "slack").await,
        ConnectionSearch::RegistryUnreachable
    );
    assert_eq!(
        search(&listing(Vec::new()), "slack").await,
        ConnectionSearch::NotFound
    );
}

#[tokio::test]
async fn the_cancel_command_stops_a_search_and_not_the_next_one() {
    let url = "https://a.example/mcp";
    let setup = setup(
        MockServerRegistry::listing(vec![entry("io.github.a/slack", url)]),
        servers(&[(url, Server::Silent)]),
    );
    let command = |name: &str| Command::ConnectionSearch {
        service: ConnectionText::new(name).unwrap(),
    };
    let cancel = async {
        setup.servers.reached.notified().await;
        setup
            .search
            .try_handle(Command::ConnectionSearchCancel)
            .await
    };
    let (searched, cancelled) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(setup.search.try_handle(command("slack")), cancel)
    })
    .await
    .expect("the search stops");
    assert_eq!(cancelled, Ok(CommandOutcome::Accepted));
    assert_eq!(
        searched,
        Ok(CommandOutcome::ConnectionSearch {
            search: ConnectionSearch::Cancelled
        })
    );
    let next = setup.search.try_handle(command("gmail")).await;
    assert!(
        matches!(
            next,
            Ok(CommandOutcome::ConnectionSearch {
                search: ConnectionSearch::Found { .. }
            })
        ),
        "{next:?}"
    );
}
