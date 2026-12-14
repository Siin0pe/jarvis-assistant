//! The connections' MCP servers online (ADR-0102): [`HttpConnector`]
//! implements the protocol's [`McpConnector`] with rmcp's Streamable HTTP
//! client and its implementation of the MCP authorization (OAuth 2.1 with
//! PKCE, protected resource metadata, Client ID Metadata Document first,
//! then Dynamic Client Registration).
//!
//! The tokens go to the [`ConnectionVault`], the system credential store,
//! never to a file or a log; rmcp's own lines are kept out of the log but
//! for its errors (`jarvis-storage`'s `quiet_mcp`).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_protocol::{
    ClientRegistration, ConnectError, Connection, ConnectionAuthorization, ConnectionFailure,
    ConnectionMetadata, ConnectionUrl, ConnectionVault, Lang, McpConnector, McpSession,
};
use reqwest::Client;
use rmcp::ServiceExt;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::auth::{
    AuthClient, AuthorizationManager, AuthorizationRequest, AuthorizationSession,
};
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use tokio_util::sync::CancellationToken;

use crate::convert;
use crate::session::RmcpSession;

mod browser;
mod callback;
mod failure;
mod vault;

pub use browser::{Browser, SystemBrowser};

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

/// Reaches the connections' servers over Streamable HTTP and signs in to
/// them in the browser.
pub struct HttpConnector {
    vault: Arc<dyn ConnectionVault>,
    browser: Arc<dyn Browser>,
    authorization_wait: Duration,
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
            authorization_wait: AUTHORIZATION_WAIT,
        }
    }

    /// Waits `wait` for a sign-in's answer rather than
    /// [`AUTHORIZATION_WAIT`]: a test's shorter time.
    #[must_use]
    pub fn with_authorization_wait(mut self, wait: Duration) -> Self {
        self.authorization_wait = wait;
        self
    }

    /// An authorization manager for `connection`'s server, its tokens in
    /// the vault.
    async fn manager(&self, connection: &Connection) -> Result<AuthorizationManager, ConnectError> {
        let mut manager = AuthorizationManager::new(connection.url.as_str())
            .await
            .map_err(|err| failure::auth(&err))?;
        manager.set_credential_store(vault::VaultCredentials::new(
            Arc::clone(&self.vault),
            connection.id.clone(),
        ));
        Ok(manager)
    }
}

/// The HTTP client of the MCP requests: the system's TLS and proxy, a time
/// limit to reach the server, none on a whole response, which may be a
/// stream of events.
fn http_client() -> Result<Client, ConnectError> {
    Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .build()
        .map_err(|err| ConnectError::Failed {
            failure: ConnectionFailure::Unreachable,
            detail: format!("the HTTP client cannot be built: {err}"),
        })
}

#[async_trait]
impl McpConnector for HttpConnector {
    async fn inspect(&self, url: &ConnectionUrl) -> Result<ConnectionMetadata, ConnectError> {
        let manager = AuthorizationManager::new(url.as_str())
            .await
            .map_err(|err| failure::auth(&err))?;
        let resolution = manager
            .resolve_metadata()
            .await
            .map_err(|err| failure::auth(&err))?;
        if !resolution.source.is_discovered() {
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
        let registration = if documents {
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
                scopes: metadata.scopes_supported.unwrap_or_default(),
                registration,
            }),
        })
    }

    async fn connect(&self, connection: &Connection) -> Result<Box<dyn McpSession>, ConnectError> {
        let mut manager = self.manager(connection).await?;
        // Kept tokens configure the client; without any, the requests go
        // without a token and a server that wants one answers 401.
        manager
            .initialize_from_store()
            .await
            .map_err(|err| failure::auth(&err))?;
        let client = AuthClient::new(http_client()?, manager);
        let transport = StreamableHttpClientTransport::with_client(
            client,
            StreamableHttpClientTransportConfig::with_uri(connection.url.as_str()),
        );
        let stop = CancellationToken::new();
        // A child token: rmcp cancels its own when the connection ends, and
        // `stop` must tell only a stop Jarvis asked for.
        let service =
            ().serve_with_ct(transport, stop.child_token())
                .await
                .map_err(|err| failure::initialization(&err))?;
        let tools = service
            .peer()
            .list_all_tools()
            .await
            .map_err(|err| failure::request(&err))?;
        let tools = tools.into_iter().map(convert::tool_spec).collect();
        tracing::info!(connection_id = %connection.id, "MCP server online connected");
        Ok(Box::new(RmcpSession::run(
            connection.id.owner(),
            connection.id.to_string(),
            tools,
            None,
            service,
            stop,
        )))
    }

    async fn authorize(&self, connection: &Connection, lang: Lang) -> Result<(), ConnectError> {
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
        let request = AuthorizationRequest::new(callback.redirect_uri())
            .with_client_metadata_url(CLIENT_METADATA_URL)
            .with_client_name(CLIENT_NAME)
            .with_application_type("native");
        let session = AuthorizationSession::new(manager, request)
            .await
            .map_err(|(_manager, err)| failure::auth(&err))?;
        browser::open(&self.browser, session.get_authorization_url()).await?;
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
        tracing::info!(connection_id = %connection.id, "signed in to an MCP server online");
        Ok(())
    }

    async fn forget(&self, connection: &Connection) -> Result<(), ConnectError> {
        let vault = Arc::clone(&self.vault);
        let id = connection.id.clone();
        match tokio::task::spawn_blocking(move || vault.clear(&id)).await {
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
