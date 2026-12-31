//! A plugin's declared accounts (`[[accounts]]`, primitive Compte): the core
//! signs in with OAuth 2.1 code + PKCE, keeps the long token (refresh) in the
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
    AuthUrl, AuthorizationCode, ClientId, CsrfToken, HttpRequest, HttpResponse, PkceCodeChallenge,
    PkceCodeVerifier, RefreshToken, RequestTokenError, Scope, TokenResponse, TokenUrl,
};
use reqwest::redirect::Policy;
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use tokio::sync::OwnedMutexGuard;
use tokio_util::sync::CancellationToken;

use super::HttpConnector;
use super::callback::{self, Callback};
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

/// Whether the token endpoint honoured every scope `asked`: a service that
/// names none is taken at its word (RFC 6749 §5.1).
fn honoured(tokens: &Tokens, asked: &[String]) -> bool {
    match &tokens.granted {
        Some(granted) => covers(granted, asked),
        None => true,
    }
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
    let (url, state) = oauth
        .authorize_url(CsrfToken::new_random)
        .add_scopes(account.scopes.iter().map(|scope| Scope::new(scope.clone())))
        .set_pkce_challenge(challenge)
        .url();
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
    let oauth = BasicClient::new(ClientId::new(account.client_id.clone()))
        .set_token_uri(TokenUrl::new(account.token_url.as_str().to_owned()).map_err(address)?)
        .set_redirect_uri(oauth2::RedirectUrl::new(redirect).map_err(address)?);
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
    let oauth = BasicClient::new(ClientId::new(account.client_id.clone()))
        .set_token_uri(TokenUrl::new(account.token_url.as_str().to_owned()).map_err(address)?);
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
        let callback = Callback::bind().await.map_err(|err| ConnectError::Failed {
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
                    .map_err(callback::CallbackError::into_connect_error)?
            }
        };
        if answer.state != *page.state.secret() {
            return Err(refused("the redirect's state is not the request's"));
        }
        let http = http_client()?;
        let tokens = exchange(account, &http, redirect, answer.code, page.verifier).await?;
        if !honoured(&tokens, &account.scopes) {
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
                    token: cached.access.clone(),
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
        let http = http_client()?;
        let tokens = match refresh_access(account, &http, long_token).await {
            Ok(tokens) => tokens,
            Err(ConnectError::AuthorizationRequired) => {
                clear_grant(Arc::clone(&self.vault), key.clone(), guard).await?;
                self.account_tokens.lock().remove(&key);
                return Ok(None);
            }
            Err(err) => return Err(err),
        };
        if !honoured(&tokens, &account.scopes) {
            clear_grant(Arc::clone(&self.vault), key.clone(), guard).await?;
            self.account_tokens.lock().remove(&key);
            return Ok(None);
        }
        let guard = if let Some(refresh) = tokens.refresh.clone() {
            save_grant(Arc::clone(&self.vault), key.clone(), refresh, scopes, guard).await?
        } else {
            guard
        };
        let access = remember(self, &key, &tokens, &account.scopes);
        drop(guard);
        Ok(Some(AccountToken {
            account_id: account.id.clone(),
            token: access,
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
mod tests {
    use super::*;

    #[test]
    fn a_plugin_account_key_is_under_plugin_and_not_mcp() {
        let key = key(&PluginId::new("jarvis.echo"), &AccountId::new("echo"));
        assert_eq!(key.as_str(), "plugin:jarvis.echo:echo");
    }

    #[test]
    fn a_grant_covers_only_the_scopes_it_was_given() {
        let granted = vec!["read".to_owned(), "write".to_owned()];
        assert!(covers(&granted, &["read".to_owned()]));
        assert!(!covers(&granted, &["read".to_owned(), "delete".to_owned()]));
    }

    #[test]
    fn a_token_answer_that_names_fewer_scopes_is_not_honoured() {
        let asked = vec!["read".to_owned(), "write".to_owned()];
        let named: oauth2::basic::BasicTokenResponse = serde_json::from_value(serde_json::json!({
            "access_token": "short-secret",
            "token_type": "Bearer",
            "expires_in": 30,
            "refresh_token": "long-secret",
            "scope": "read"
        }))
        .unwrap();
        let tokens = Tokens::from(named);
        assert_eq!(tokens.granted, Some(vec!["read".to_owned()]));
        assert!(!honoured(&tokens, &asked));

        let silent: oauth2::basic::BasicTokenResponse = serde_json::from_value(serde_json::json!({
            "access_token": "short-secret",
            "token_type": "Bearer",
            "expires_in": 30,
            "refresh_token": "long-secret"
        }))
        .unwrap();
        assert!(honoured(&Tokens::from(silent), &asked));
    }

    #[test]
    fn a_short_token_and_its_storage_hide_the_token() {
        let tokens = Tokens {
            access: "short-secret".to_owned(),
            refresh: Some("long-secret".to_owned()),
            lasts: Some(Duration::from_secs(30)),
            granted: None,
        };
        let cached = CachedToken {
            access: tokens.access.clone(),
            until: Instant::now(),
            scopes: vec!["read".to_owned()],
        };
        assert!(!format!("{cached:?}").contains("short-secret"));
        let token = AccountToken {
            account_id: AccountId::new("echo"),
            token: tokens.access,
        };
        assert!(!format!("{token:?}").contains("short-secret"));
    }

    #[test]
    fn a_long_refresh_token_is_kept_in_pieces() {
        let long = "a".repeat(CONNECTION_ENV_VALUE_MAX_CHARS * 2 + 1);
        assert_eq!(pieces(&long).count(), 3);
    }

    #[test]
    fn a_token_that_lasts_absurdly_long_is_not_added_to_the_clock() {
        let connector = HttpConnector::new(
            Arc::new(Vault::default()) as Arc<dyn ConnectionVault>,
            Arc::new(NoBrowser),
        );
        let key = key(&PluginId::new("jarvis.echo"), &AccountId::new("echo"));
        let tokens = Tokens {
            access: "short-secret".to_owned(),
            refresh: None,
            lasts: Some(Duration::MAX),
            granted: None,
        };
        assert_eq!(
            remember(&connector, &key, &tokens, &["read".to_owned()]),
            "short-secret"
        );
        let cached = connector.account_tokens.lock();
        let entry = cached.get(&key).unwrap();
        assert!(!(entry.until > Instant::now()));
    }

    #[derive(Default)]
    struct Vault(parking_lot::Mutex<std::collections::HashMap<ConnectionSecret, String>>);

    impl ConnectionVault for Vault {
        fn load(
            &self,
            _id: &ConnectionId,
            secret: &ConnectionSecret,
        ) -> Result<Option<String>, StoreError> {
            Ok(self.0.lock().get(secret).cloned())
        }

        fn save(
            &self,
            _id: &ConnectionId,
            secret: &ConnectionSecret,
            value: &str,
        ) -> Result<(), StoreError> {
            self.0.lock().insert(secret.clone(), value.to_owned());
            Ok(())
        }

        fn clear(&self, _id: &ConnectionId, secret: &ConnectionSecret) -> Result<(), StoreError> {
            self.0.lock().remove(secret);
            Ok(())
        }
    }

    struct NoBrowser;

    impl super::super::Browser for NoBrowser {
        fn open(&self, _url: &str) -> Result<(), String> {
            Ok(())
        }
    }

    async fn guard() -> OwnedMutexGuard<()> {
        Arc::new(tokio::sync::Mutex::new(())).lock_owned().await
    }

    #[tokio::test]
    async fn a_cancelled_vault_write_holds_the_lock_until_it_ends() {
        let entered = Arc::new(tokio::sync::Notify::new());
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        let vault: Arc<dyn ConnectionVault> = Arc::new(Vault::default());
        let gate = Arc::new(tokio::sync::Mutex::new(()));
        let held = Arc::clone(&gate).lock_owned().await;
        let notify = Arc::clone(&entered);
        let task = tokio::spawn(on_vault(vault, held, move |_| {
            notify.notify_one();
            go_rx.recv().unwrap();
            Ok::<(), ConnectError>(())
        }));
        entered.notified().await;
        task.abort();
        tokio::task::yield_now().await;
        assert!(
            Arc::clone(&gate).try_lock_owned().is_err(),
            "the lock is still held while the vault work runs"
        );
        go_tx.send(()).unwrap();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
        loop {
            match Arc::clone(&gate).try_lock_owned() {
                Ok(_) => break,
                Err(_) if tokio::time::Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                Err(_) => panic!("the lock was never released"),
            }
        }
    }

    fn decl(scopes: &[&str]) -> AccountDecl {
        AccountDecl {
            id: AccountId::new("echo"),
            name: jarvis_protocol::Localized::en_fr("Echo account", "Compte Écho"),
            authorization_url: jarvis_protocol::ConnectionUrl::parse(
                "https://accounts.example/authorize",
            )
            .unwrap(),
            token_url: jarvis_protocol::ConnectionUrl::parse("https://accounts.example/token")
                .unwrap(),
            client_id: "jarvis-echo".to_owned(),
            scopes: scopes.iter().map(|&scope| scope.to_owned()).collect(),
        }
    }

    #[tokio::test]
    async fn a_linked_account_lends_only_its_short_token_and_unlink_clears_it() {
        let vault = Arc::new(Vault::default());
        let plugin = PluginId::new("jarvis.echo");
        let key = key(&plugin, &AccountId::new("echo"));
        let long = "long-refresh-token";
        let short = "short-access-token";
        save_grant(
            Arc::clone(&vault) as Arc<dyn ConnectionVault>,
            key.clone(),
            long.to_owned(),
            vec!["read".to_owned()],
            guard().await,
        )
        .await
        .unwrap();
        let connector = HttpConnector::new(
            Arc::clone(&vault) as Arc<dyn ConnectionVault>,
            Arc::new(NoBrowser),
        );
        connector.account_tokens.lock().insert(
            key,
            CachedToken {
                access: short.to_owned(),
                until: Instant::now() + Duration::from_secs(60),
                scopes: vec!["read".to_owned()],
            },
        );
        let account = decl(&["read"]);
        let lent = connector.token(&plugin, &account).await.unwrap().unwrap();
        assert_eq!(lent.token, short);
        assert_ne!(lent.token, long);
        assert!(!format!("{lent:?}").contains(short));

        connector
            .forget(&plugin, &AccountId::new("echo"))
            .await
            .unwrap();
        assert!(connector.token(&plugin, &account).await.unwrap().is_none());
        assert!(vault.0.lock().is_empty());
    }

    #[tokio::test]
    async fn a_grant_is_kept_in_the_vault_as_pieces_and_cleared_whole() {
        let vault = Arc::new(Vault::default());
        let key = key(&PluginId::new("jarvis.echo"), &AccountId::new("echo"));
        let long = "r".repeat(CONNECTION_ENV_VALUE_MAX_CHARS + 4);
        save_grant(
            Arc::clone(&vault) as Arc<dyn ConnectionVault>,
            key.clone(),
            long.clone(),
            vec!["read".to_owned()],
            guard().await,
        )
        .await
        .unwrap();
        let loaded = load_grant(
            Arc::clone(&vault) as Arc<dyn ConnectionVault>,
            key.clone(),
            guard().await,
        )
        .await
        .unwrap()
        .1
        .unwrap();
        assert_eq!(loaded.0, long);
        assert_eq!(loaded.1, ["read"]);
        assert!(vault.0.lock().len() > 1, "the long token is cut in pieces");

        clear_grant(
            Arc::clone(&vault) as Arc<dyn ConnectionVault>,
            key.clone(),
            guard().await,
        )
        .await
        .unwrap();
        assert!(
            load_grant(
                Arc::clone(&vault) as Arc<dyn ConnectionVault>,
                key,
                guard().await,
            )
            .await
            .unwrap()
            .1
            .is_none()
        );
        assert!(vault.0.lock().is_empty());
    }
}
