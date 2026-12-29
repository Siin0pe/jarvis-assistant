//! The authorization code flow of a public client with PKCE (RFC 7636), with
//! `oauth2`: rmcp's always adds `resource` (RFC 8707), which Entra is
//! reported to refuse.

use std::time::Duration;

use oauth2::basic::{BasicClient, BasicErrorResponseType, BasicTokenResponse};
use oauth2::{
    AuthUrl, AuthorizationCode, ClientId, CsrfToken, HttpRequest, HttpResponse, PkceCodeChallenge,
    PkceCodeVerifier, RedirectUrl, RefreshToken, RequestTokenError, Scope, TokenResponse, TokenUrl,
};
use reqwest::{Client, Url};

use super::client::MicrosoftClient;
use super::failure::MicrosoftError;

/// The rights asked: a refresh token, the account's address, reading mails and
/// writing drafts, and sending a mail. A sign-in kept without one of them must
/// not be used (`tokens`).
pub(super) const SCOPES: [&str; 4] = ["offline_access", "User.Read", "Mail.ReadWrite", "Mail.Send"];

/// What the token endpoint gave. No `Debug`: it holds tokens.
pub(super) struct Tokens {
    pub(super) access: String,
    /// Microsoft replaces the refresh token at each use; `None` keeps the
    /// one in hand.
    pub(super) refresh: Option<String>,
    /// How long the access token lasts, when said.
    pub(super) lasts: Option<Duration>,
}

impl From<BasicTokenResponse> for Tokens {
    fn from(answer: BasicTokenResponse) -> Self {
        Self {
            access: answer.access_token().secret().to_owned(),
            refresh: answer
                .refresh_token()
                .map(|token| token.secret().to_owned()),
            lasts: answer.expires_in(),
        }
    }
}

/// A sign-in page under way: its address, and what its answer is checked and
/// exchanged with.
pub(super) struct Page {
    pub(super) url: Url,
    pub(super) state: CsrfToken,
    pub(super) verifier: PkceCodeVerifier,
}

fn address(err: oauth2::url::ParseError) -> MicrosoftError {
    MicrosoftError::Refused(format!("an address cannot be read: {err}"))
}

fn refused(reason: &str) -> MicrosoftError {
    MicrosoftError::Refused(reason.to_owned())
}

/// The sign-in page of the application `id`, answered at `redirect`.
pub(super) fn page(
    client: &MicrosoftClient,
    id: &str,
    redirect: String,
) -> Result<Page, MicrosoftError> {
    let authorize = AuthUrl::new(client.authorize.as_str().to_owned()).map_err(address)?;
    let oauth = BasicClient::new(ClientId::new(id.to_owned()))
        .set_auth_uri(authorize)
        .set_redirect_uri(RedirectUrl::new(redirect).map_err(address)?);
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let (url, state) = oauth
        .authorize_url(CsrfToken::new_random)
        .add_scopes(SCOPES.map(|scope| Scope::new(scope.to_owned())))
        .set_pkce_challenge(challenge)
        .url();
    Ok(Page {
        url,
        state,
        verifier,
    })
}

/// Exchanges the `code` of a sign-in answered at `redirect`.
pub(super) async fn exchange(
    client: &MicrosoftClient,
    http: &Client,
    id: &str,
    redirect: String,
    code: String,
    verifier: PkceCodeVerifier,
) -> Result<Tokens, MicrosoftError> {
    let token = TokenUrl::new(client.token.as_str().to_owned()).map_err(address)?;
    let oauth = BasicClient::new(ClientId::new(id.to_owned()))
        .set_token_uri(token)
        .set_redirect_uri(RedirectUrl::new(redirect).map_err(address)?);
    let carry = |request| send(http.clone(), request);
    oauth
        .exchange_code(AuthorizationCode::new(code))
        .set_pkce_verifier(verifier)
        .request_async(&carry)
        .await
        .map(Tokens::from)
        .map_err(|err| failed(&err))
}

/// A new access token from `refresh`.
pub(super) async fn refresh(
    client: &MicrosoftClient,
    http: &Client,
    id: &str,
    refresh: String,
) -> Result<Tokens, MicrosoftError> {
    let token = TokenUrl::new(client.token.as_str().to_owned()).map_err(address)?;
    let oauth = BasicClient::new(ClientId::new(id.to_owned())).set_token_uri(token);
    let refresh = RefreshToken::new(refresh);
    let carry = |request| send(http.clone(), request);
    oauth
        .exchange_refresh_token(&refresh)
        .request_async(&carry)
        .await
        .map(Tokens::from)
        .map_err(|err| match err {
            // The token no longer works: only the user can give another.
            RequestTokenError::ServerResponse(answer)
                if matches!(answer.error(), BasicErrorResponseType::InvalidGrant) =>
            {
                MicrosoftError::SignIn
            }
            other => failed(&other),
        })
}

/// What went wrong, by its kind alone: a parse error holds the answer.
fn failed(
    err: &RequestTokenError<reqwest::Error, oauth2::basic::BasicErrorResponse>,
) -> MicrosoftError {
    match err {
        RequestTokenError::ServerResponse(answer) => {
            MicrosoftError::Refused(format!("the token endpoint answered {}", answer.error()))
        }
        RequestTokenError::Request(err) => MicrosoftError::Unreachable(format!(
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
