//! A plugin's declared accounts (`[[accounts]]`, primitive Compte): the core
//! signs in with OAuth 2.0 code + PKCE, keeps the long token (refresh) in the
//! credential store and lends a short access token per call. No token is
//! logged, shown by `Debug`, or kept in a file.

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use jarvis_protocol::{
    AccountConnector, AccountDecl, AccountId, AccountToken, CONNECTION_ENV_VALUE_MAX_CHARS,
    ConnectError, ConnectionFailure, ConnectionId, ConnectionSecret, ConnectionVault, Lang,
    PluginId, StoreError,
};
use oauth2::basic::{BasicClient, BasicErrorResponseType};
use oauth2::{
    AuthType, AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, HttpRequest,
    HttpResponse, PkceCodeChallenge, PkceCodeVerifier, RefreshToken, RequestTokenError, Scope,
    TokenResponse, TokenUrl,
};
use reqwest::redirect::Policy;
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use tokio::sync::OwnedMutexGuard;
use tokio_util::sync::CancellationToken;

use super::HttpConnector;
use super::callback::{Callback, CallbackError};
use super::{CachedToken, browser};

/// How long one request to the token endpoint may take: 30 s, a tool's time.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// What the token endpoint gave. No `Debug`: it holds tokens.
struct Tokens {
    access: String,
    refresh: Option<String>,
    lasts: Option<Duration>,
    /// The scopes the token endpoint named, `None` when it named none.
    granted: Option<Vec<String>>,
}

impl From<oauth2::basic::BasicTokenResponse> for Tokens {
    fn from(answer: oauth2::basic::BasicTokenResponse) -> Self {
        Self {
            access: answer.access_token().secret().to_owned(),
            refresh: answer
                .refresh_token()
                .map(|token| token.secret().to_owned()),
            lasts: answer.expires_in(),
            granted: answer.scopes().map(|scopes| {
                scopes
                    .iter()
                    .map(|scope| scope.as_str().to_owned())
                    .collect()
            }),
        }
    }
}

/// Whether the token endpoint honoured every scope `asked`: `offline_access`
/// is honoured by having a long token (`has_refresh`), since it names no right
/// of the short one; a service that names no scope is taken at its word (RFC
/// 6749 §5.1).
fn honoured(tokens: &Tokens, asked: &[String], has_refresh: bool) -> bool {
    let Some(granted) = &tokens.granted else {
        return true;
    };
    if covers(granted, asked) {
        return true;
    }
    has_refresh
        && asked
            .iter()
            .filter(|scope| scope.as_str() != "offline_access")
            .all(|scope| granted.contains(scope))
}

/// A sign-in page under way: its address and what checks and exchanges its
/// answer.
struct Page {
    url: Url,
    state: CsrfToken,
    verifier: PkceCodeVerifier,
}

/// What the vault keeps of an account: its refresh token in pieces and the
/// scopes its grant covers.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    generation: u8,
    parts: u16,
    scopes: Vec<String>,
}

/// The vault key of a plugin account: `plugin:<plugin id>:<account id>`.
fn key(plugin_id: &PluginId, account_id: &AccountId) -> ConnectionId {
    ConnectionId::new(format!(
        "plugin:{}:{}",
        plugin_id.as_str(),
        account_id.as_str()
    ))
}

fn vault_error(err: &StoreError) -> ConnectError {
    let detail = match err {
        StoreError::Read(_) => "the credential store cannot be read",
        StoreError::Write(_) => "the credential store refused the value",
    };
    ConnectError::Failed {
        failure: ConnectionFailure::VaultUnavailable,
        detail: detail.to_owned(),
    }
}

fn thread_error(err: &tokio::task::JoinError) -> ConnectError {
    ConnectError::Failed {
        failure: ConnectionFailure::VaultUnavailable,
        detail: format!("the credential store's thread ended: {err}"),
    }
}

fn refused(detail: &str) -> ConnectError {
    ConnectError::Failed {
        failure: ConnectionFailure::AuthorizationRefused,
        detail: detail.to_owned(),
    }
}

fn unreachable(detail: &str) -> ConnectError {
    ConnectError::Failed {
        failure: ConnectionFailure::Unreachable,
        detail: detail.to_owned(),
    }
}

fn unreadable() -> ConnectError {
    ConnectError::Failed {
        failure: ConnectionFailure::VaultUnavailable,
        detail: "the kept sign-in cannot be read".to_owned(),
    }
}

/// The HTTP client of the token requests: the system's TLS and proxy, no
/// redirect, which would carry a code or a token elsewhere.
fn http_client() -> Result<Client, ConnectError> {
    Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .redirect(Policy::none())
        .build()
        .map_err(|err| unreachable(&format!("the HTTP client cannot be built: {err}")))
}

/// The official clients compiled into a release build, as a JSON list of
/// `{ "clientId", "clientSecret", "tokenUrl" }`; empty in a build without
/// them ([`ADR-0238`]).
const OFFICIAL_CLIENTS: Option<&str> = option_env!("JARVIS_OFFICIAL_OAUTH_CLIENTS");

/// The secret of the official client registered for `account`, only when
/// both the client id and the token address are the compiled pair: a
/// manifest cannot send an official secret elsewhere.
fn official_client_secret(account: &AccountDecl) -> Option<ClientSecret> {
    let table: serde_json::Value = serde_json::from_str(OFFICIAL_CLIENTS?).ok()?;
    table
        .as_array()?
        .iter()
        .find(|entry| {
            entry.get("clientId").and_then(serde_json::Value::as_str)
                == Some(account.client_id.as_str())
                && entry.get("tokenUrl").and_then(serde_json::Value::as_str)
                    == Some(account.token_url.as_str())
        })
        .and_then(|entry| {
            entry
                .get("clientSecret")
                .and_then(serde_json::Value::as_str)
        })
        .filter(|secret| !secret.is_empty())
        .map(|secret| ClientSecret::new(secret.to_owned()))
}

/// Whether `account` is a Microsoft work or school account: its sign-in is
/// on `/organizations`.
fn of_an_organization(account: &AccountDecl) -> bool {
    Url::parse(account.authorization_url.as_str()).is_ok_and(|url| {
        url.host_str() == Some("login.microsoftonline.com")
            && url.path().starts_with("/organizations/")
    })
}

/// What a sign-in that came back without a code is to `account`: a consent
/// missing on an organisation's account is its administrator's to give.
fn sign_in_failed(account: &AccountDecl, err: CallbackError) -> ConnectError {
    match err {
        CallbackError::ConsentMissing if of_an_organization(account) => ConnectError::Failed {
            failure: ConnectionFailure::AdminApprovalNeeded,
            detail: "the organization has not approved the client".to_owned(),
        },
        other => other.into_connect_error(),
    }
}

/// The sign-in page for `account`, answered at `redirect`.
fn page(account: &AccountDecl, redirect: String) -> Result<Page, ConnectError> {
    let address = |err: oauth2::url::ParseError| {
        refused(&format!("an account address cannot be read: {err}"))
    };
    let oauth = BasicClient::new(ClientId::new(account.client_id.clone()))
        .set_auth_uri(AuthUrl::new(account.authorization_url.as_str().to_owned()).map_err(address)?)
        .set_token_uri(TokenUrl::new(account.token_url.as_str().to_owned()).map_err(address)?)
        .set_redirect_uri(oauth2::RedirectUrl::new(redirect).map_err(address)?);
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let mut request = oauth
        .authorize_url(CsrfToken::new_random)
        .add_scopes(account.scopes.iter().map(|scope| Scope::new(scope.clone())))
        .set_pkce_challenge(challenge);
    for (name, value) in &account.authorization_parameters {
        request = request.add_extra_param(name.as_str(), value.as_str());
    }
    let (url, state) = request.url();
    Ok(Page {
        url,
        state,
        verifier,
    })
}

/// Exchanges the authorization `code` answered at `redirect`.
async fn exchange(
    account: &AccountDecl,
    http: &Client,
    redirect: String,
    code: String,
    verifier: PkceCodeVerifier,
) -> Result<Tokens, ConnectError> {
    let address = |err: oauth2::url::ParseError| {
        refused(&format!("an account address cannot be read: {err}"))
    };
    let mut oauth = BasicClient::new(ClientId::new(account.client_id.clone()))
        .set_token_uri(TokenUrl::new(account.token_url.as_str().to_owned()).map_err(address)?)
        .set_redirect_uri(oauth2::RedirectUrl::new(redirect).map_err(address)?);
    if let Some(secret) = official_client_secret(account) {
        oauth = oauth
            .set_client_secret(secret)
            .set_auth_type(AuthType::RequestBody);
    }
    let carry = |request| send(http.clone(), request);
    oauth
        .exchange_code(AuthorizationCode::new(code))
        .set_pkce_verifier(verifier)
        .request_async(&carry)
        .await
        .map(Tokens::from)
        .map_err(|err| failed(&err))
}

/// A new short token from `refresh`.
async fn refresh_access(
    account: &AccountDecl,
    http: &Client,
    long: String,
) -> Result<Tokens, ConnectError> {
    let address = |err: oauth2::url::ParseError| {
        refused(&format!("an account address cannot be read: {err}"))
    };
    let mut oauth = BasicClient::new(ClientId::new(account.client_id.clone()))
        .set_token_uri(TokenUrl::new(account.token_url.as_str().to_owned()).map_err(address)?);
    if let Some(secret) = official_client_secret(account) {
        oauth = oauth
            .set_client_secret(secret)
            .set_auth_type(AuthType::RequestBody);
    }
    let token = RefreshToken::new(long);
    let carry = |request| send(http.clone(), request);
    oauth
        .exchange_refresh_token(&token)
        .request_async(&carry)
        .await
        .map(Tokens::from)
        .map_err(|err| match err {
            RequestTokenError::ServerResponse(answer)
                if matches!(answer.error(), BasicErrorResponseType::InvalidGrant) =>
            {
                ConnectError::AuthorizationRequired
            }
            other => failed(&other),
        })
}

/// What went wrong, by its kind alone: a parse error holds the answer.
fn failed(
    err: &RequestTokenError<reqwest::Error, oauth2::basic::BasicErrorResponse>,
) -> ConnectError {
    match err {
        RequestTokenError::ServerResponse(answer) => {
            refused(&format!("the token endpoint answered {}", answer.error()))
        }
        RequestTokenError::Request(err) => unreachable(&format!(
            "the token endpoint did not answer: {}",
            cause(err)
        )),
        RequestTokenError::Parse(..) => refused("the token endpoint's answer cannot be read"),
        RequestTokenError::Other(_) => refused("an unexpected answer of the token endpoint"),
    }
}

/// The kind of a request's failure, without its address.
fn cause(err: &reqwest::Error) -> &'static str {
    if err.is_timeout() {
        "timed out"
    } else if err.is_connect() {
        "no connection"
    } else {
        "the request failed"
    }
}

/// `oauth2`'s request sent with Jarvis's own `reqwest`.
async fn send(http: Client, request: HttpRequest) -> Result<HttpResponse, reqwest::Error> {
    let response = http.execute(request.try_into()?).await?;
    let status = response.status();
    let headers = response.headers().clone();
    let mut answer = HttpResponse::new(response.bytes().await?.to_vec());
    *answer.status_mut() = status;
    *answer.headers_mut() = headers;
    Ok(answer)
}

/// Whether `granted` covers every scope of `asked`.
fn covers(granted: &[String], asked: &[String]) -> bool {
    asked.iter().all(|scope| granted.contains(scope))
}

/// `token` cut where one more character would pass what the store keeps.
fn pieces(token: &str) -> impl Iterator<Item = &str> {
    let mut rest = token;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut units = 0;
        let end = rest
            .char_indices()
            .find(|(_, c)| {
                units += c.len_utf16();
                units > CONNECTION_ENV_VALUE_MAX_CHARS
            })
            .map_or(rest.len(), |(at, _)| at);
        let (piece, left) = rest.split_at(end);
        rest = left;
        Some(piece)
    })
}

/// Runs `work` on the credential store with `guard` held, and gives the guard
/// back with its result: a caller that stops waiting never lets another task
/// touch the account while the store is being written.
async fn on_vault<T: Send + 'static>(
    vault: Arc<dyn ConnectionVault>,
    guard: OwnedMutexGuard<()>,
    work: impl FnOnce(&dyn ConnectionVault) -> Result<T, ConnectError> + Send + 'static,
) -> Result<(OwnedMutexGuard<()>, T), ConnectError> {
    match tokio::task::spawn_blocking(move || work(vault.as_ref()).map(|done| (guard, done))).await
    {
        Ok(result) => result,
        Err(err) => Err(thread_error(&err)),
    }
}

/// The refresh token and scopes kept for `key`, `None` when there is no
/// grant.
async fn load_grant(
    vault: Arc<dyn ConnectionVault>,
    key: ConnectionId,
    guard: OwnedMutexGuard<()>,
) -> Result<(OwnedMutexGuard<()>, Option<(String, Vec<String>)>), ConnectError> {
    on_vault(vault, guard, move |vault| {
        let Some(text) = vault
            .load(&key, &ConnectionSecret::OAuth)
            .map_err(|err| vault_error(&err))?
        else {
            return Ok(None);
        };
        let header: Header =
            serde_json::from_str(&text).map_err(|_quotes_the_value| unreadable())?;
        let mut refresh = String::new();
        for index in 0..header.parts {
            let part = vault
                .load(
                    &key,
                    &ConnectionSecret::OAuthPart {
                        generation: header.generation,
                        index,
                    },
                )
                .map_err(|err| vault_error(&err))?;
            let Some(part) = part else {
                return Err(unreadable());
            };
            refresh.push_str(&part);
        }
        Ok(Some((refresh, header.scopes)))
    })
    .await
}

/// Keeps `refresh` and `scopes` for `key` under a new generation, then
/// erases the previous one.
async fn save_grant(
    vault: Arc<dyn ConnectionVault>,
    key: ConnectionId,
    refresh: String,
    scopes: Vec<String>,
    guard: OwnedMutexGuard<()>,
) -> Result<OwnedMutexGuard<()>, ConnectError> {
    let (guard, ()) = on_vault(vault, guard, move |vault| {
        let previous = vault
            .load(&key, &ConnectionSecret::OAuth)
            .map_err(|err| vault_error(&err))?
            .and_then(|text| serde_json::from_str::<Header>(&text).ok());
        let generation = previous
            .as_ref()
            .map_or(0, |previous| u8::from(previous.generation == 0));
        clear_generation(vault, &key, generation)?;
        let mut parts = 0;
        for (index, part) in (0..).zip(pieces(&refresh)) {
            vault
                .save(
                    &key,
                    &ConnectionSecret::OAuthPart { generation, index },
                    part,
                )
                .map_err(|err| vault_error(&err))?;
            parts = index + 1;
        }
        let header = Header {
            generation,
            parts,
            scopes,
        };
        let text = serde_json::to_string(&header).map_err(|err| ConnectError::Failed {
            failure: ConnectionFailure::VaultUnavailable,
            detail: err.to_string(),
        })?;
        vault
            .save(&key, &ConnectionSecret::OAuth, &text)
            .map_err(|err| vault_error(&err))?;
        if let Some(previous) = previous
            && previous.generation != generation
        {
            clear_generation(vault, &key, previous.generation)?;
        }
        Ok(())
    })
    .await?;
    Ok(guard)
}

/// Erases every piece of `key`'s grant: the header first, so nothing is read
/// back, then both generations.
async fn clear_grant(
    vault: Arc<dyn ConnectionVault>,
    key: ConnectionId,
    guard: OwnedMutexGuard<()>,
) -> Result<OwnedMutexGuard<()>, ConnectError> {
    let (guard, ()) = on_vault(vault, guard, move |vault| {
        vault
            .clear(&key, &ConnectionSecret::OAuth)
            .map_err(|err| vault_error(&err))?;
        clear_generation(vault, &key, 0)?;
        clear_generation(vault, &key, 1)
    })
    .await?;
    Ok(guard)
}

/// Erases the pieces of `generation`, the last first, so that a stop leaves
/// no hole that would hide the ones after it.
fn clear_generation(
    vault: &dyn ConnectionVault,
    key: &ConnectionId,
    generation: u8,
) -> Result<(), ConnectError> {
    let mut kept = 0;
    while kept < u16::MAX {
        let secret = ConnectionSecret::OAuthPart {
            generation,
            index: kept,
        };
        if vault
            .load(key, &secret)
            .map_err(|err| vault_error(&err))?
            .is_none()
        {
            break;
        }
        kept += 1;
    }
    for index in (0..kept).rev() {
        vault
            .clear(key, &ConnectionSecret::OAuthPart { generation, index })
            .map_err(|err| vault_error(&err))?;
    }
    Ok(())
}

/// The per-account lock, made on first use.
fn account_lock(connector: &HttpConnector, key: &ConnectionId) -> Arc<tokio::sync::Mutex<()>> {
    connector
        .account_locks
        .lock()
        .entry(key.clone())
        .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
        .clone()
}

/// Keeps `tokens` as `key`'s short token in memory and returns it.
fn remember(
    connector: &HttpConnector,
    key: &ConnectionId,
    tokens: &Tokens,
    scopes: &[String],
) -> String {
    let now = Instant::now();
    let until = tokens
        .lasts
        .filter(|lasts| !lasts.is_zero())
        .and_then(|lasts| now.checked_add(lasts))
        .unwrap_or(now);
    let cached = CachedToken {
        access: tokens.access.clone(),
        until,
        scopes: scopes.to_vec(),
    };
    connector.account_tokens.lock().insert(key.clone(), cached);
    tokens.access.clone()
}

/// A new short token of `key`'s grant, `None` when the grant is over and was
/// erased.
async fn renew(
    connector: &HttpConnector,
    account: &AccountDecl,
    key: &ConnectionId,
    long_token: String,
    scopes: Vec<String>,
    guard: OwnedMutexGuard<()>,
) -> Result<Option<String>, ConnectError> {
    let http = http_client()?;
    let tokens = match refresh_access(account, &http, long_token).await {
        Ok(tokens) => tokens,
        Err(ConnectError::AuthorizationRequired) => {
            clear_grant(Arc::clone(&connector.vault), key.clone(), guard).await?;
            connector.account_tokens.lock().remove(key);
            return Ok(None);
        }
        Err(err) => return Err(err),
    };
    if !honoured(&tokens, &account.scopes, true) {
        clear_grant(Arc::clone(&connector.vault), key.clone(), guard).await?;
        connector.account_tokens.lock().remove(key);
        return Ok(None);
    }
    let guard = if let Some(refresh) = tokens.refresh.clone() {
        save_grant(
            Arc::clone(&connector.vault),
            key.clone(),
            refresh,
            scopes,
            guard,
        )
        .await?
    } else {
        guard
    };
    let access = remember(connector, key, &tokens, &account.scopes);
    drop(guard);
    Ok(Some(access))
}

#[async_trait]
impl AccountConnector for HttpConnector {
    async fn linked(
        &self,
        plugin_id: &PluginId,
        account: &AccountDecl,
    ) -> Result<bool, ConnectError> {
        let key = key(plugin_id, &account.id);
        let guard = account_lock(self, &key).lock_owned().await;
        let (guard, loaded) = load_grant(Arc::clone(&self.vault), key, guard).await?;
        drop(guard);
        let Some((_, scopes)) = loaded else {
            return Ok(false);
        };
        Ok(covers(&scopes, &account.scopes))
    }

    async fn authorize(
        &self,
        plugin_id: &PluginId,
        account: &AccountDecl,
        lang: Lang,
        cancel: &CancellationToken,
    ) -> Result<(), ConnectError> {
        let callback = Callback::bind_localhost()
            .await
            .map_err(|err| ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationRefused,
                detail: format!("no local address for the sign-in: {err}"),
            })?;
        let redirect = callback.redirect_uri();
        let page = page(account, redirect.clone())?;
        browser::open(&self.browser, page.url.as_str()).await?;
        let answer = tokio::select! {
            biased;
            () = cancel.cancelled() => {
                return Err(refused("the sign-in was cancelled"));
            }
            answer = tokio::time::timeout(self.authorization_wait, callback.answer(lang)) => {
                answer
                    .map_err(|_elapsed| ConnectError::Failed {
                        failure: ConnectionFailure::AuthorizationTimedOut,
                        detail: "the sign-in page got no answer in time".to_owned(),
                    })?
                    .map_err(|err| sign_in_failed(account, err))?
            }
        };
        if answer.state != *page.state.secret() {
            return Err(refused("the redirect's state is not the request's"));
        }
        let http = http_client()?;
        let tokens = exchange(account, &http, redirect, answer.code, page.verifier).await?;
        if !honoured(&tokens, &account.scopes, tokens.refresh.is_some()) {
            return Err(refused("the service granted fewer scopes than asked"));
        }
        let Some(refresh) = tokens.refresh.clone() else {
            return Err(refused("the service gave no long token"));
        };
        let key = key(plugin_id, &account.id);
        let guard = account_lock(self, &key).lock_owned().await;
        if cancel.is_cancelled() {
            return Err(refused("the sign-in was cancelled"));
        }
        let _guard = save_grant(
            Arc::clone(&self.vault),
            key.clone(),
            refresh,
            account.scopes.clone(),
            guard,
        )
        .await?;
        remember(self, &key, &tokens, &account.scopes);
        tracing::info!(plugin_id = %plugin_id, account_id = %account.id, "plugin account linked");
        Ok(())
    }

    async fn token(
        &self,
        plugin_id: &PluginId,
        account: &AccountDecl,
    ) -> Result<Option<AccountToken>, ConnectError> {
        let key = key(plugin_id, &account.id);
        let guard = account_lock(self, &key).lock_owned().await;
        {
            let tokens = self.account_tokens.lock();
            if let Some(cached) = tokens.get(&key)
                && cached.until > Instant::now()
                && covers(&cached.scopes, &account.scopes)
            {
                return Ok(Some(AccountToken {
                    account_id: account.id.clone(),
                    token: Some(cached.access.clone()),
                }));
            }
        }
        let (guard, loaded) = load_grant(Arc::clone(&self.vault), key.clone(), guard).await?;
        let Some((long_token, scopes)) = loaded else {
            self.account_tokens.lock().remove(&key);
            return Ok(None);
        };
        if !covers(&scopes, &account.scopes) {
            return Ok(None);
        }
        // The grant is there: a failure from here on still names the account,
        // so that a server with a second one never takes this one for
        // unlinked and acts from the other.
        let token = match renew(self, account, &key, long_token, scopes, guard).await {
            Ok(Some(access)) => Some(access),
            Ok(None) => return Ok(None),
            Err(err) => {
                tracing::warn!(plugin_id = %plugin_id, account_id = %account.id, error = %err, "a linked account's token could not be had");
                None
            }
        };
        Ok(Some(AccountToken {
            account_id: account.id.clone(),
            token,
        }))
    }

    async fn forget(
        &self,
        plugin_id: &PluginId,
        account_id: &AccountId,
    ) -> Result<(), ConnectError> {
        let key = key(plugin_id, account_id);
        let guard = account_lock(self, &key).lock_owned().await;
        self.account_tokens.lock().remove(&key);
        let _guard = clear_grant(Arc::clone(&self.vault), key, guard).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
