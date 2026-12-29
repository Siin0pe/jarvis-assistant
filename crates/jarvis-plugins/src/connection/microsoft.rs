//! Outlook over Microsoft Graph (ADR-0189), in place of an MCP server: the
//! sign-in in the browser with Jarvis's Microsoft client, and a session whose
//! tools are Graph requests. A connection is Outlook's by its address.

use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{
    ClientRegistration, ConnectError, ConnectionAuthorization, ConnectionFailure, ConnectionId,
    ConnectionMetadata, ConnectionUrl, ConnectionVault, Lang, McpSession,
};
use reqwest::Client;
use reqwest::redirect::Policy;

use super::account::AccountLookup;
use super::browser::{self, Browser};
use super::callback::{Callback, CallbackError};

mod access;
mod aliases;
mod calendar;
mod client;
mod failure;
mod graph;
mod oauth;
mod service;
mod session;
mod tokens;
mod tools;

pub use client::{MicrosoftClient, microsoft_client};

use access::{Access, Slots};
use failure::MicrosoftError;
use graph::Graph;
use service::Service;
use session::OutlookSession;

/// How long one request to Microsoft may take: 30 s, a tool's time
/// (spec §6.2).
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// The Outlook side of the connector.
pub(super) struct Microsoft {
    client: Option<Arc<MicrosoftClient>>,
    slots: Slots,
}

impl Microsoft {
    /// Signs in with `client`; without one, nothing is offered.
    pub(super) fn new(client: Option<MicrosoftClient>) -> Self {
        Self {
            client: client.map(Arc::new),
            slots: Slots::default(),
        }
    }

    /// Whether `url` is an Outlook connection's.
    pub(super) fn serves(url: &ConnectionUrl) -> bool {
        Service::from_url(url).is_some()
    }

    pub(super) fn can_sign_in(&self) -> bool {
        self.client
            .as_ref()
            .is_some_and(|client| client.id.is_some())
    }

    /// The client and its id, which a build made without it does not have.
    fn registered(&self) -> Result<(&Arc<MicrosoftClient>, &str), ConnectError> {
        self.client
            .as_ref()
            .and_then(|client| client.id.as_deref().map(|id| (client, id)))
            .ok_or_else(|| ConnectError::Failed {
                failure: ConnectionFailure::ClientMissing,
                detail: "this build has no Microsoft client".to_owned(),
            })
    }

    /// How Outlook signs in, known without asking anyone.
    pub(super) fn inspect(&self, url: &ConnectionUrl) -> ConnectionMetadata {
        let registration = if self.can_sign_in() {
            ClientRegistration::Registered
        } else {
            ClientRegistration::Unsupported
        };
        let scopes = Service::from_url(url)
            .map_or_default(Service::scopes)
            .iter()
            .map(|&scope| scope.to_owned())
            .collect();
        ConnectionMetadata {
            // A copy: the trait lends the URL.
            url: url.clone(),
            authorization: Some(ConnectionAuthorization {
                issuer: None,
                scopes,
                registration,
            }),
        }
    }

    pub(super) async fn connect(
        &self,
        id: &ConnectionId,
        url: &ConnectionUrl,
        vault: &Arc<dyn ConnectionVault>,
    ) -> Result<Box<dyn McpSession>, ConnectError> {
        let Some(service) = Service::from_url(url) else {
            return Err(ConnectError::Failed {
                failure: ConnectionFailure::NotMcp,
                detail: "this address is not an Outlook service".to_owned(),
            });
        };
        let (client, _) = self.registered()?;
        let http = http_client()?;
        let access = Access::new(
            &self.slots,
            id,
            Arc::clone(vault),
            Some(Arc::clone(client)),
            // A copy of the handle: the session and the lookup share it.
            http.clone(),
        );
        // Refreshing now proves the kept sign-in still works.
        let token = access.token().await?;
        let account = if let Ok(url) = client.graph.join("me?$select=userPrincipalName") {
            let lookup = AccountLookup {
                url,
                pointer: "/userPrincipalName",
            };
            lookup.read(&http, &token).await
        } else {
            None
        };
        // A copy: the session keeps its own base address.
        let graph = Graph::new(client.graph.clone(), http, access);
        tracing::info!(connection_id = %id, "Outlook connected");
        Ok(Box::new(OutlookSession::new(service, graph, account)))
    }

    pub(super) async fn authorize(
        &self,
        id: &ConnectionId,
        url: &ConnectionUrl,
        vault: &Arc<dyn ConnectionVault>,
        browser: &Arc<dyn Browser>,
        wait: Duration,
        lang: Lang,
    ) -> Result<(), ConnectError> {
        let Some(service) = Service::from_url(url) else {
            return Err(ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationUnsupported,
                detail: "this address is not an Outlook service".to_owned(),
            });
        };
        let (client, application) = self.registered()?;
        // Bound first: the redirect names its port.
        let callback = Callback::bind_localhost()
            .await
            .map_err(|err| ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationRefused,
                detail: format!("no local address for the sign-in: {err}"),
            })?;
        let redirect = callback.redirect_uri();
        // A copy: the page and the exchange both name the redirect.
        let page = oauth::page(client, application, redirect.clone(), service.scopes())?;
        browser::open(browser, page.url.as_str()).await?;
        let answer = tokio::time::timeout(wait, callback.answer(lang))
            .await
            .map_err(|_elapsed| ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationTimedOut,
                detail: "the sign-in page got no answer in time".to_owned(),
            })?
            .map_err(CallbackError::into_connect_error)?;
        if answer.state != *page.state.secret() {
            return Err(MicrosoftError::Refused(
                "the redirect's state is not the request's".to_owned(),
            )
            .into());
        }
        let http = http_client()?;
        let tokens = oauth::exchange(
            client,
            &http,
            application,
            redirect,
            answer.code,
            page.verifier,
        )
        .await?;
        let access = Access::new(
            &self.slots,
            id,
            Arc::clone(vault),
            Some(Arc::clone(client)),
            http,
        );
        access.signed_in(tokens).await?;
        tracing::info!(connection_id = %id, "signed in to Outlook");
        Ok(())
    }

    /// Erases `id`'s sign-in, in a build without the client too.
    pub(super) async fn forget(
        &self,
        id: &ConnectionId,
        vault: &Arc<dyn ConnectionVault>,
    ) -> Result<(), ConnectError> {
        let access = Access::new(
            &self.slots,
            id,
            Arc::clone(vault),
            // A copy of the handle: the access holds its own.
            self.client.clone(),
            http_client()?,
        );
        access.forget().await?;
        Ok(())
    }
}

/// The HTTP client of Microsoft's requests: the system's TLS and proxy, and
/// no redirect, which would carry a code or a token elsewhere.
fn http_client() -> Result<Client, ConnectError> {
    Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .redirect(Policy::none())
        .build()
        .map_err(|err| ConnectError::Failed {
            failure: ConnectionFailure::Unreachable,
            detail: format!("the HTTP client cannot be built: {err}"),
        })
}
