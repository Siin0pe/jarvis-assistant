//! The connector against a fake MCP server online and its fake
//! authorization server (`connection/fake.rs`): the connection without a
//! sign-in, the sign-in in a fake browser with its tokens in a vault, a
//! refusal, a page left unanswered, the metadata, signing out.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use jarvis_plugins::{
    Browser, HttpConnector, Kept, KnownFailure, Offered, RegisteredClient, RegisteredServer,
    Reworded,
};
use jarvis_protocol::{
    ClientRegistration, ConnectError, Connection, ConnectionFailure, ConnectionId,
    ConnectionSecret, ConnectionText, ConnectionUrl, ConnectionVault, Lang, McpConnector,
    StoreError, ToolCall, ToolCallId, ToolContent, ToolOutcome, TurnId,
};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

#[path = "connection/account.rs"]
mod account;
#[path = "connection/agenda.rs"]
mod agenda;
#[path = "connection/approval.rs"]
mod approval;
#[path = "connection/fake.rs"]
mod fake;
#[path = "connection/object_lookup.rs"]
mod object_lookup;
#[path = "connection/translated.rs"]
mod translated;

use fake::{Behaviour, Fake};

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

/// A browser that follows the sign-in page's redirect as a user who says
/// yes would, and keeps the address it was asked to open.
#[derive(Default)]
struct FollowingBrowser(Mutex<Vec<String>>);

impl Browser for FollowingBrowser {
    fn open(&self, url: &str) -> Result<(), String> {
        self.0.lock().push(url.to_owned());
        let url = url.to_owned();
        tokio::spawn(async move {
            // The redirect lands on Jarvis's local address, which answers.
            if let Err(err) = reqwest::get(url).await {
                panic!("the fake browser could not follow the sign-in: {err}");
            }
        });
        Ok(())
    }
}

/// A browser whose page nobody answers.
struct IdleBrowser;

impl Browser for IdleBrowser {
    fn open(&self, _url: &str) -> Result<(), String> {
        Ok(())
    }
}

fn connection(fake: &Fake) -> Connection {
    let (Ok(name), Ok(url)) = (
        ConnectionText::new("Agenda"),
        ConnectionUrl::parse(&fake.mcp()),
    ) else {
        panic!("the fake's address is not a connection's");
    };
    Connection::Online {
        id: ConnectionId::new("agenda-1"),
        name,
        url,
        publisher: None,
    }
}

fn call(connection: &Connection) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("call-1"),
        plugin_id: connection.id().owner(),
        tool: fake::TOOL.to_owned(),
        arguments: serde_json::json!({}),
        decision: None,
        summary: None,
        label: None,
    }
}

async fn calls_the_tool(session: &dyn jarvis_protocol::McpSession, connection: &Connection) {
    let result = session
        .call(
            &TurnId::new("turn-1"),
            Lang::Fr,
            &call(connection),
            CancellationToken::new(),
        )
        .await;
    assert_eq!(result.outcome, ToolOutcome::Done, "{result:?}");
}

#[tokio::test]
async fn connects_without_a_sign_in_to_a_server_that_asks_none() {
    let fake = Fake::start(Behaviour::default()).await;
    let connector = HttpConnector::new(Arc::new(MemoryVault::default()), Arc::new(IdleBrowser));
    let connection = connection(&fake);
    let session = connector.connect(&connection).await.unwrap();
    let names: Vec<_> = session
        .tools()
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(names, [fake::TOOL]);
    calls_the_tool(session.as_ref(), &connection).await;
    session.stop().await;
}

#[tokio::test]
async fn signs_in_in_the_browser_then_connects_with_the_tokens_kept() {
    let fake = Fake::start(Behaviour {
        requires_token: true,
        ..Behaviour::default()
    })
    .await;
    let vault = Arc::new(MemoryVault::default());
    let browser = Arc::new(FollowingBrowser::default());
    let connector = HttpConnector::new(
        Arc::clone(&vault) as Arc<dyn ConnectionVault>,
        Arc::clone(&browser) as Arc<dyn Browser>,
    );
    let connection = connection(&fake);

    assert_eq!(
        connector.connect(&connection).await.err(),
        Some(ConnectError::AuthorizationRequired)
    );

    connector.authorize(&connection, Lang::Fr).await.unwrap();
    let opened = browser.0.lock().clone();
    assert_eq!(opened.len(), 1);
    assert!(opened[0].starts_with(&format!("{}/authorize?", fake.base)));
    assert!(
        opened[0].contains("code_challenge_method=S256"),
        "{}",
        opened[0]
    );
    let kept = vault
        .0
        .lock()
        .get(&(connection.id().clone(), ConnectionSecret::OAuth))
        .cloned()
        .expect("tokens kept");
    assert!(kept.contains(fake::ACCESS_TOKEN));
    assert!(!kept.contains("header.payload.signature"), "{kept}");

    let session = connector.connect(&connection).await.unwrap();
    calls_the_tool(session.as_ref(), &connection).await;
    session.stop().await;
    let bearer = format!("Bearer {}", fake::ACCESS_TOKEN);
    assert!(
        fake.behaviour
            .lock()
            .authorizations
            .iter()
            .any(|seen| seen.as_deref() == Some(bearer.as_str()))
    );
    assert_eq!(fake.behaviour.lock().grants, ["authorization_code"]);

    connector.forget(&connection).await.unwrap();
    assert!(vault.0.lock().is_empty());
    assert_eq!(
        connector.connect(&connection).await.err(),
        Some(ConnectError::AuthorizationRequired)
    );
}

#[tokio::test]
async fn a_refusal_in_the_browser_keeps_no_token() {
    let fake = Fake::start(Behaviour {
        requires_token: true,
        refuses: true,
        ..Behaviour::default()
    })
    .await;
    let vault = Arc::new(MemoryVault::default());
    let connector = HttpConnector::new(
        Arc::clone(&vault) as Arc<dyn ConnectionVault>,
        Arc::new(FollowingBrowser::default()),
    );
    let refused = connector.authorize(&connection(&fake), Lang::En).await;
    assert!(
        matches!(
            refused,
            Err(ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationRefused,
                ..
            })
        ),
        "{refused:?}"
    );
    assert!(vault.0.lock().is_empty());
}

#[tokio::test]
async fn a_sign_in_page_left_unanswered_times_out() {
    let fake = Fake::start(Behaviour {
        requires_token: true,
        ..Behaviour::default()
    })
    .await;
    let connector = HttpConnector::new(Arc::new(MemoryVault::default()), Arc::new(IdleBrowser))
        .with_authorization_wait(Duration::from_millis(300));
    let waited = connector.authorize(&connection(&fake), Lang::Fr).await;
    assert!(
        matches!(
            waited,
            Err(ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationTimedOut,
                ..
            })
        ),
        "{waited:?}"
    );
}

#[tokio::test]
async fn reads_how_the_server_signs_in_before_any_sign_in() {
    let fake = Fake::start(Behaviour {
        requires_token: true,
        ..Behaviour::default()
    })
    .await;
    let connector = HttpConnector::new(Arc::new(MemoryVault::default()), Arc::new(IdleBrowser));
    let url = ConnectionUrl::parse(&fake.mcp()).unwrap();
    let metadata = connector.inspect(&url).await.unwrap();
    assert_eq!(metadata.url, url);
    let authorization = metadata.authorization.expect("an authorization");
    assert_eq!(authorization.issuer.as_deref(), Some(fake.base.as_str()));
    assert_eq!(authorization.scopes, ["agenda.read"]);
    assert_eq!(authorization.registration, ClientRegistration::Dynamic);
}

#[tokio::test]
async fn an_address_nobody_answers_is_unreachable() {
    // A port just freed: nothing listens there.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let connector = HttpConnector::new(Arc::new(MemoryVault::default()), Arc::new(IdleBrowser));
    let connection = Connection::Online {
        id: ConnectionId::new("nobody"),
        name: ConnectionText::new("Personne").unwrap(),
        url: ConnectionUrl::parse(&format!("http://127.0.0.1:{port}/mcp")).unwrap(),
        publisher: None,
    };
    let failed = connector.connect(&connection).await;
    assert!(
        matches!(
            failed,
            Err(ConnectError::Failed {
                failure: ConnectionFailure::Unreachable,
                ..
            })
        ),
        "{:?}",
        failed.err()
    );
}

/// How the server at `origin` is signed in to with a client registered by hand; `client` is
/// what the build has.
/// The fake's tool, one argument kept from the model.
const OFFERED: Offered = Offered {
    kept: Kept::AllBut(&[]),
    reworded: &[Reworded {
        tool: fake::TOOL,
        description: "Today's events",
        without: &["draftId"],
        described: &[],
    }],
    translated: &[],
};

fn registered(origin: reqwest::Url, client: Option<RegisteredClient>) -> Vec<RegisteredServer> {
    vec![RegisteredServer {
        origin,
        client,
        scopes: vec!["agenda.own".to_owned()],
        parameters: vec![("access_type", "offline")],
        known_failures: &[KnownFailure {
            says: "no mailbox here",
            means: "Link another account.",
        }],
        offered: OFFERED,
        object_lookup: None,
        next_event: None,
        account: None,
    }]
}

fn known_client() -> RegisteredClient {
    RegisteredClient {
        id: fake::CLIENT_ID.to_owned(),
        secret: fake::CLIENT_SECRET.to_owned(),
    }
}

/// A server like Google's: it registers no client, and answers without a
/// token.
#[tokio::test]
async fn a_registered_client_signs_in_without_a_401_and_refreshes_with_its_secret() {
    let fake = Fake::start(Behaviour {
        registers_none: true,
        token_lifetime: Some(Duration::ZERO),
        ..Behaviour::default()
    })
    .await;
    let vault = Arc::new(MemoryVault::default());
    let browser = Arc::new(FollowingBrowser::default());
    let connector = HttpConnector::new(
        Arc::clone(&vault) as Arc<dyn ConnectionVault>,
        Arc::clone(&browser) as Arc<dyn Browser>,
    )
    .with_registered(registered(
        reqwest::Url::parse(&fake.base).unwrap(),
        Some(known_client()),
    ));
    let connection = connection(&fake);

    assert_eq!(
        connector.connect(&connection).await.err(),
        Some(ConnectError::AuthorizationRequired)
    );
    assert_eq!(fake.behaviour.lock().authorizations, []);

    connector.authorize(&connection, Lang::Fr).await.unwrap();
    let page = reqwest::Url::parse(&browser.0.lock()[0]).unwrap();
    let asked: HashMap<_, _> = page.query_pairs().into_owned().collect();
    assert_eq!(asked["client_id"], fake::CLIENT_ID);
    assert_eq!(asked["scope"], "agenda.own");
    assert_eq!(asked["access_type"], "offline");
    assert!(!page.as_str().contains(fake::CLIENT_SECRET));
    assert!(
        !vault.0.lock()[&(connection.id().clone(), ConnectionSecret::OAuth)]
            .contains(fake::CLIENT_SECRET)
    );

    fake.behaviour.lock().requires_token = true;
    let session = connector.connect(&connection).await.unwrap();
    calls_the_tool(session.as_ref(), &connection).await;
    // An error the server is known for is explained to the model.
    fake.behaviour.lock().call_error = Some("There is no mailbox here.");
    let failed = session
        .call(
            &TurnId::new("turn-1"),
            Lang::Fr,
            &call(&connection),
            CancellationToken::new(),
        )
        .await;
    assert_eq!(failed.outcome, ToolOutcome::Failed);
    let text = |text: &str| ToolContent::Text {
        text: text.to_owned(),
    };
    assert_eq!(
        failed.content,
        [
            text("There is no mailbox here."),
            text("Link another account.")
        ]
    );
    session.stop().await;
    let grants = fake.behaviour.lock().grants.clone();
    assert_eq!(grants[..2], ["authorization_code", "refresh_token"]);
}

#[tokio::test]
async fn a_build_without_the_client_says_so_and_opens_no_page() {
    let fake = Fake::start(Behaviour {
        registers_none: true,
        ..Behaviour::default()
    })
    .await;
    let browser = Arc::new(FollowingBrowser::default());
    let connector = HttpConnector::new(
        Arc::new(MemoryVault::default()),
        Arc::clone(&browser) as Arc<dyn Browser>,
    )
    .with_registered(registered(reqwest::Url::parse(&fake.base).unwrap(), None));
    let connection = connection(&fake);
    for failed in [
        connector.connect(&connection).await.err(),
        connector.authorize(&connection, Lang::Fr).await.err(),
    ] {
        assert!(
            matches!(
                failed,
                Some(ConnectError::Failed {
                    failure: ConnectionFailure::ClientMissing,
                    ..
                })
            ),
            "{failed:?}"
        );
    }
    assert!(browser.0.lock().is_empty());
    assert!(!connector.can_sign_in(connection.url().unwrap()));
    let metadata = connector.inspect(connection.url().unwrap()).await.unwrap();
    assert_eq!(
        metadata.authorization.unwrap().registration,
        ClientRegistration::Unsupported
    );
}

#[tokio::test]
async fn reads_a_registered_server_with_the_rights_jarvis_asks() {
    let fake = Fake::start(Behaviour {
        registers_none: true,
        ..Behaviour::default()
    })
    .await;
    let connector = HttpConnector::new(Arc::new(MemoryVault::default()), Arc::new(IdleBrowser))
        .with_registered(registered(
            reqwest::Url::parse(&fake.base).unwrap(),
            Some(known_client()),
        ));
    let url = ConnectionUrl::parse(&fake.mcp()).unwrap();
    let authorization = connector
        .inspect(&url)
        .await
        .unwrap()
        .authorization
        .unwrap();
    assert_eq!(authorization.registration, ClientRegistration::Registered);
    assert!(connector.can_sign_in(&url));
    let other = ConnectionUrl::parse("https://notes.example/mcp").unwrap();
    assert!(connector.can_sign_in(&other));
    assert_eq!(authorization.scopes, ["agenda.own"]);
}

#[tokio::test]
async fn a_dead_path_of_a_host_that_publishes_a_sign_in_asks_for_none() {
    // What the search of a server relies on (ADR-0140): only a server that
    // answers in MCP, or asks for a token, is kept.
    let fake = Fake::start(Behaviour {
        requires_token: true,
        ..Behaviour::default()
    })
    .await;
    let connector = HttpConnector::new(Arc::new(MemoryVault::default()), Arc::new(IdleBrowser));
    let mut connection = connection(&fake);
    let Connection::Online { url, .. } = &mut connection else {
        panic!("not an online connection");
    };
    *url = ConnectionUrl::parse(&format!("{}/dead", fake.base)).unwrap();
    let refused = connector.connect(&connection).await.err();
    assert!(
        matches!(refused, Some(ConnectError::Failed { .. })),
        "{refused:?}"
    );
}

#[tokio::test]
async fn a_redirect_is_followed_on_the_same_origin_only() {
    // A server found by a search is anyone's (ADR-0140): it must not send
    // Jarvis's requests to another host, this machine's included.
    let fake = Fake::start(Behaviour::default()).await;
    let other = Fake::start(Behaviour::default()).await;
    let connector = HttpConnector::new(Arc::new(MemoryVault::default()), Arc::new(IdleBrowser));
    let mut connection = connection(&fake);
    let Connection::Online { url, .. } = &mut connection else {
        panic!("not an online connection");
    };
    *url = ConnectionUrl::parse(&format!("{}/moved", fake.base)).unwrap();

    fake.behaviour.lock().moved_to = Some(other.mcp());
    let refused = connector.connect(&connection).await.err();
    assert!(
        matches!(refused, Some(ConnectError::Failed { .. })),
        "{refused:?}"
    );
    assert_eq!(other.behaviour.lock().authorizations, []);

    fake.behaviour.lock().moved_to = Some(fake.mcp());
    let session = connector.connect(&connection).await.unwrap();
    session.stop().await;
}
