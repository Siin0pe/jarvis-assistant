//! The connections' MCP servers (ADR-0102, ADR-0181): [`HttpConnector`]
//! implements the protocol's [`McpConnector`] for a server online with
//! rmcp's Streamable HTTP client and its implementation of the MCP
//! authorization (OAuth 2.1 with PKCE, protected resource metadata, Client ID
//! Metadata Document first, then Dynamic Client Registration), and for a
//! local program over stdio (`local.rs`).
//!
//! Outlook has no MCP server: `microsoft.rs` answers the same port for its
//! address (ADR-0189).
//!
//! The tokens and the local variables' values go to the [`ConnectionVault`],
//! the system credential store, never to a file or a log; rmcp's own lines
//! are kept out of the log but for its errors (`jarvis-storage`'s
//! `quiet_mcp`).

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use jarvis_protocol::{
    ClientRegistration, ConnectError, Connection, ConnectionAuthorization, ConnectionFailure,
    ConnectionId, ConnectionMetadata, ConnectionUrl, ConnectionVault, Lang, McpConnector,
    McpSession,
};
use reqwest::Client;
use reqwest::redirect::Policy;
use rmcp::model::{
    ClientCapabilities, ClientConfig, ElicitationCapability, FormElicitationCapability,
    ProtocolVersion,
};
use rmcp::service::{ClientLifecycleMode, serve_client_with_lifecycle_and_ct};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::auth::{
    AuthClient, AuthorizationManager, AuthorizationRequest, AuthorizationSession, OAuthClientConfig,
};
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use tokio_util::sync::CancellationToken;

use crate::convert;
use crate::offered::Offered;
use crate::session::RmcpSession;

mod account;
mod browser;
mod callback;
mod failure;
mod google;
mod known;
mod local;
mod microsoft;
mod plugin_accounts;
mod registered;
mod registry;
mod vault;

pub use account::AccountLookup;
pub use browser::{Browser, SystemBrowser};
pub use google::{google_agenda_home_line, google_servers};
pub use known::known_services;
use microsoft::Microsoft;
pub use microsoft::{MicrosoftClient, microsoft_client};
pub use registered::{RegisteredClient, RegisteredServer};
pub use registry::McpRegistry;

/// The HTTPS address of Jarvis's Client ID Metadata Document: an
/// authorization server that supports them reads Jarvis's name and its
/// loopback redirect there, and keeps no registration (the MCP
/// specification's preferred client registration).
pub const CLIENT_METADATA_URL: &str = "https://raw.githubusercontent.com/Siin0pe/jarvis-assistant/main/docs/oauth/client-metadata.json";

/// The name Jarvis gives an authorization server that registers it
/// dynamically.
pub const CLIENT_NAME: &str = "Jarvis";

/// How long a sign-in page may stay open without an answer: 10 minutes,
/// the longest lifetime RFC 6749 §4.1.2 recommends for an authorization
/// code, the time a user has to read and answer the page.
pub const AUTHORIZATION_WAIT: Duration = Duration::from_secs(600);

/// How long reaching a server's address may take before it counts as
/// unreachable: 30 s, a tool's time (spec §6.2).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// What is cached in memory for one linked plugin account: the short token
/// and the scopes it was granted for.
#[derive(Clone)]
pub(crate) struct CachedToken {
    access: String,
    until: Instant,
    scopes: Vec<String>,
}

impl std::fmt::Debug for CachedToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CachedToken").finish_non_exhaustive()
    }
}

/// Reaches the connections' servers over Streamable HTTP and signs in to
/// them in the browser.
pub struct HttpConnector {
    vault: Arc<dyn ConnectionVault>,
    browser: Arc<dyn Browser>,
    registered: Vec<RegisteredServer>,
    /// Outlook, which no MCP server serves (ADR-0189).
    microsoft: Microsoft,
    authorization_wait: Duration,
    /// The short tokens of the plugins' linked accounts, in memory only.
    account_tokens: parking_lot::Mutex<std::collections::HashMap<ConnectionId, CachedToken>>,
    /// One lock per plugin account around its cache and refresh.
    account_locks:
        parking_lot::Mutex<std::collections::HashMap<ConnectionId, Arc<tokio::sync::Mutex<()>>>>,
}

impl std::fmt::Debug for HttpConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpConnector")
            .field("authorization_wait", &self.authorization_wait)
            .finish_non_exhaustive()
    }
}

impl HttpConnector {
    /// Keeps the tokens in `vault` and opens the sign-in pages with
    /// `browser`.
    #[must_use]
    pub fn new(vault: Arc<dyn ConnectionVault>, browser: Arc<dyn Browser>) -> Self {
        Self {
            vault,
            browser,
            registered: Vec::new(),
            microsoft: Microsoft::new(None),
            authorization_wait: AUTHORIZATION_WAIT,
            account_tokens: parking_lot::Mutex::new(std::collections::HashMap::new()),
            account_locks: parking_lot::Mutex::new(std::collections::HashMap::new()),
        }
    }

    /// Signs in to `servers` with the client registered for each.
    #[must_use]
    pub fn with_registered(mut self, servers: Vec<RegisteredServer>) -> Self {
        self.registered = servers;
        self
    }

    /// Signs in to Outlook with `client`.
    #[must_use]
    pub fn with_microsoft(mut self, client: Option<MicrosoftClient>) -> Self {
        self.microsoft = Microsoft::new(client);
        self
    }

    /// How `url` is signed in to, when its client was registered by hand.
    fn registered(&self, url: &ConnectionUrl) -> Option<&RegisteredServer> {
        self.registered.iter().find(|server| server.serves(url))
    }

    /// Waits `wait` for a sign-in's answer rather than
    /// [`AUTHORIZATION_WAIT`]: a test's shorter time.
    #[must_use]
    pub fn with_authorization_wait(mut self, wait: Duration) -> Self {
        self.authorization_wait = wait;
        self
    }

    /// An authorization manager for an online `connection`'s server, its
    /// tokens in the vault.
    async fn manager(&self, connection: &Connection) -> Result<AuthorizationManager, ConnectError> {
        let Some(url) = connection.url() else {
            return Err(ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationUnsupported,
                detail: "a local server has no sign-in".to_owned(),
            });
        };
        let mut manager = AuthorizationManager::new(url.as_str())
            .await
            .map_err(|err| failure::auth(&err))?;
        manager.set_credential_store(vault::VaultCredentials::new(
            Arc::clone(&self.vault),
            // A copy: the store outlives the borrowed connection.
            connection.id().clone(),
        ));
        Ok(manager)
    }
}

/// The most redirects one request follows: rmcp's own limit.
const REDIRECTS_MAX: usize = 10;

/// rmcp's redirect policy for its default client, which a client of our own
/// loses: only a 307 or a 308 to the same origin is followed. Any other would
/// let a server send Jarvis's requests elsewhere, to this machine or its
/// network included.
fn same_origin_redirects() -> Policy {
    Policy::custom(|attempt| {
        let keeps_body = matches!(
            attempt.status(),
            reqwest::StatusCode::TEMPORARY_REDIRECT | reqwest::StatusCode::PERMANENT_REDIRECT
        );
        let same_origin = attempt
            .previous()
            .first()
            .is_some_and(|first| first.origin() == attempt.url().origin());
        if !keeps_body || !same_origin || attempt.previous().len() > REDIRECTS_MAX {
            attempt.stop()
        } else {
            attempt.follow()
        }
    })
}

/// The HTTP client of the MCP requests: the system's TLS and proxy, a time
/// limit to reach the server, none on a whole response, which may be a
/// stream of events, and [`same_origin_redirects`].
fn http_client() -> Result<Client, ConnectError> {
    Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .redirect(same_origin_redirects())
        .build()
        .map_err(|err| ConnectError::Failed {
            failure: ConnectionFailure::Unreachable,
            detail: format!("the HTTP client cannot be built: {err}"),
        })
}

/// `server`'s client, which a build made without it does not have.
fn registered_client(server: &RegisteredServer) -> Result<&RegisteredClient, ConnectError> {
    server.client.as_ref().ok_or_else(|| ConnectError::Failed {
        failure: ConnectionFailure::ClientMissing,
        detail: "this build has no client for the server".to_owned(),
    })
}

/// What Jarvis says of itself as it opens a session: the newest version that
/// opens with `initialize`. rmcp's default is 2026-07-28, which has no
/// `initialize`: a server that knows it refuses the command (Google's answer
/// -32601, « Method not supported »).
fn client_info() -> ClientConfig {
    ClientConfig::default().with_protocol_version(ProtocolVersion::LATEST_WITH_INITIALIZE)
}

/// What Jarvis says of itself to a server registered by hand: also that it
/// answers an approval form ([`crate::approval`]). A server Jarvis does not
/// know is never told so, and can ask nothing.
fn client_info_with_approval() -> ClientConfig {
    let mut capabilities = ClientCapabilities::default();
    capabilities.elicitation =
        Some(ElicitationCapability::new().with_form(FormElicitationCapability::default()));
    let mut info = client_info();
    info.capabilities = capabilities;
    info
}

/// How the session of a server registered by hand opens: approvals exist
/// from 2026-07-28 on, which opens with `server/discover`. A server that
/// does not know it opens as before.
fn newest_first() -> ClientLifecycleMode {
    ClientLifecycleMode::Auto {
        preferred_versions: vec![ProtocolVersion::V_2026_07_28],
        legacy_version: Some(ProtocolVersion::LATEST_WITH_INITIALIZE),
    }
}

#[async_trait]
impl McpConnector for HttpConnector {
    fn can_sign_in(&self, url: &ConnectionUrl) -> bool {
        if Microsoft::serves(url) {
            return self.microsoft.can_sign_in();
        }
        self.registered(url)
            .is_none_or(|server| server.client.is_some())
    }

    fn home_line(&self, connection: &Connection) -> bool {
        connection
            .url()
            .and_then(|url| self.registered(url))
            .is_some_and(|server| server.home_line.is_some())
    }

    async fn inspect(&self, url: &ConnectionUrl) -> Result<ConnectionMetadata, ConnectError> {
        if Microsoft::serves(url) {
            return Ok(self.microsoft.inspect(url));
        }
        let manager = AuthorizationManager::new(url.as_str())
            .await
            .map_err(|err| failure::auth(&err))?;
        let resolution = manager
            .resolve_metadata()
            .await
            .map_err(|err| failure::auth(&err))?;
        if !resolution.source.is_discovered() {
            // Copies, here and below: the trait lends the URL.
            return Ok(ConnectionMetadata {
                url: url.clone(),
                authorization: None,
            });
        }
        let metadata = resolution.metadata;
        let documents = metadata
            .additional_fields
            .get("client_id_metadata_document_supported")
            .and_then(serde_json::Value::as_bool)
            == Some(true);
        let registered = self.registered(url);
        let registration = if registered.is_some_and(|server| server.client.is_some()) {
            ClientRegistration::Registered
        } else if documents {
            ClientRegistration::MetadataDocument
        } else if metadata.registration_endpoint.is_some() {
            ClientRegistration::Dynamic
        } else {
            ClientRegistration::Unsupported
        };
        Ok(ConnectionMetadata {
            url: url.clone(),
            authorization: Some(ConnectionAuthorization {
                issuer: metadata.issuer,
                scopes: registered.map_or_else(
                    || metadata.scopes_supported.unwrap_or_default(),
                    // A copy: the server keeps its scopes for the sign-in.
                    |server| server.scopes.clone(),
                ),
                registration,
            }),
        })
    }

    async fn connect(&self, connection: &Connection) -> Result<Box<dyn McpSession>, ConnectError> {
        let (id, url) = match connection {
            Connection::Online { id, url, .. } => (id, url),
            Connection::Local {
                id,
                command,
                args,
                env,
                ..
            } => {
                return local::connect(&self.vault, id, command, args, env, client_info()).await;
            }
        };
        if Microsoft::serves(url) {
            return self.microsoft.connect(id, url, &self.vault).await;
        }
        let mut manager = self.manager(connection).await?;
        // Kept tokens configure the client; without any, the requests go
        // without a token and a server that wants one answers 401.
        let signed_in = manager
            .initialize_from_store()
            .await
            .map_err(|err| failure::auth(&err))?;
        if let Some(server) = self.registered(url) {
            let client = registered_client(server)?;
            // Such a server may answer without a token, and list its tools
            // (Google does): no 401 would ever ask for the sign-in.
            if !signed_in {
                return Err(ConnectError::AuthorizationRequired);
            }
            // The store keeps the client's id, not the secret a refresh wants.
            manager
                .configure_client(
                    OAuthClientConfig::new(&client.id, url.as_str())
                        .with_client_secret(&client.secret),
                )
                .map_err(|err| failure::auth(&err))?;
        }
        let http = http_client()?;
        // Both are handles: the transport takes its own.
        let client = AuthClient::new(http.clone(), manager);
        let tokens = Arc::clone(&client.auth_manager);
        let transport = StreamableHttpClientTransport::with_client(
            client,
            StreamableHttpClientTransportConfig::with_uri(url.as_str()),
        );
        let stop = CancellationToken::new();
        // A child token: rmcp cancels its own when the connection ends, and
        // `stop` must tell only a stop Jarvis asked for.
        let registered = self.registered(url);
        let (info, lifecycle) = if registered.is_some() {
            (client_info_with_approval(), newest_first())
        } else {
            (client_info(), ClientLifecycleMode::Initialize)
        };
        let service =
            serve_client_with_lifecycle_and_ct(info, transport, lifecycle, stop.child_token())
                .await
                .map_err(|err| failure::initialization(&err))?;
        let lookup = registered.and_then(|server| server.account.as_ref());
        let account = async {
            let lookup = lookup?;
            let token = tokens.lock().await.get_access_token().await.ok()?;
            lookup.read(&http, &token).await
        };
        let (tools, account) = tokio::join!(service.peer().list_all_tools(), account);
        let tools = tools.map_err(|err| failure::request(&err))?;
        let offered = registered.map_or_else(Offered::default, |server| server.offered);
        let tools = offered
            .apply(tools)
            .into_iter()
            .map(convert::tool_spec)
            .collect();
        tracing::info!(connection_id = %id, "MCP server online connected");
        let session = RmcpSession::run(id.owner(), id.to_string(), tools, None, service, stop);
        let object_lookup = registered.and_then(|server| server.object_lookup);
        let cards = registered.and_then(|server| server.cards);
        let home_line = registered.and_then(|server| server.home_line);
        Ok(Box::new(
            session
                .with_offered(offered)
                .with_object_lookup(object_lookup)
                .with_cards(cards)
                .with_home_line(home_line)
                .with_account(account),
        ))
    }

    async fn authorize(&self, connection: &Connection, lang: Lang) -> Result<(), ConnectError> {
        let Some(url) = connection.url() else {
            return Err(ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationUnsupported,
                detail: "a local server has no sign-in".to_owned(),
            });
        };
        if Microsoft::serves(url) {
            return self
                .microsoft
                .authorize(
                    connection.id(),
                    url,
                    &self.vault,
                    &self.browser,
                    self.authorization_wait,
                    lang,
                )
                .await;
        }
        let registered = self
            .registered(url)
            .map(|server| registered_client(server).map(|client| (server, client)))
            .transpose()?;
        // Bound first: the redirect names its port.
        let callback = callback::Callback::bind()
            .await
            .map_err(|err| ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationRefused,
                detail: format!("no local address for the sign-in: {err}"),
            })?;
        let mut manager = self.manager(connection).await?;
        let resolution = manager
            .resolve_metadata()
            .await
            .map_err(|err| failure::auth(&err))?;
        if !resolution.source.is_discovered() {
            return Err(ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationUnsupported,
                detail: "the server publishes no authorization metadata".to_owned(),
            });
        }
        manager.set_metadata(resolution.metadata);
        let request =
            AuthorizationRequest::new(callback.redirect_uri()).with_application_type("native");
        let request = match registered {
            Some((server, client)) => request
                .with_preregistered_client(&client.id)
                .with_client_secret(&client.secret)
                .with_scopes(&server.scopes),
            None => request
                .with_client_metadata_url(CLIENT_METADATA_URL)
                .with_client_name(CLIENT_NAME),
        };
        let session = AuthorizationSession::new(manager, request)
            .await
            .map_err(|(_manager, err)| failure::auth(&err))?;
        let page = session.get_authorization_url();
        match registered.and_then(|(server, _client)| server.sign_in_page(page)) {
            Some(page) => browser::open(&self.browser, page.as_str()).await?,
            None => browser::open(&self.browser, page).await?,
        }
        let answer = tokio::time::timeout(self.authorization_wait, callback.answer(lang))
            .await
            .map_err(|_elapsed| ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationTimedOut,
                detail: "the sign-in page got no answer in time".to_owned(),
            })?
            .map_err(callback::CallbackError::into_connect_error)?;
        session
            .handle_callback_with_issuer(&answer.code, &answer.state, answer.issuer.as_deref())
            .await
            .map_err(|err| failure::auth(&err))?;
        tracing::info!(connection_id = %connection.id(), "signed in to an MCP server online");
        Ok(())
    }

    async fn forget(&self, connection: &Connection) -> Result<(), ConnectError> {
        let Some(url) = connection.url() else {
            // A local connection keeps its environment values until removal;
            // the host erases them from the vault (ADR-0181).
            return Ok(());
        };
        if Microsoft::serves(url) {
            return self.microsoft.forget(connection.id(), &self.vault).await;
        }
        let vault = Arc::clone(&self.vault);
        // A copy: the blocking task takes its own.
        let id = connection.id().clone();
        let secret = jarvis_protocol::ConnectionSecret::OAuth;
        match tokio::task::spawn_blocking(move || vault.clear(&id, &secret)).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(err)) => Err(ConnectError::Failed {
                failure: ConnectionFailure::VaultUnavailable,
                detail: err.to_string(),
            }),
            Err(err) => Err(ConnectError::Failed {
                failure: ConnectionFailure::VaultUnavailable,
                detail: format!("the credential store's thread ended: {err}"),
            }),
        }
    }
}
