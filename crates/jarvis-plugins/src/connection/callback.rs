//! The local address a sign-in comes back to (RFC 8252 §7.3): a loopback
//! port opened for one sign-in, whose redirect carries the authorization
//! code, or the refusal.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use jarvis_protocol::{ConnectError, ConnectionFailure, Lang, MessageArgs};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;

use crate::texts;

/// The path of the redirect.
pub(super) const CALLBACK_PATH: &str = "/callback";

/// The longest request head read, in bytes: 8 KiB, the limit most HTTP
/// servers set on a request's head (nginx's `large_client_header_buffers`).
const HEAD_MAX_BYTES: usize = 8 * 1024;

/// Connections read at once: a browser opens a few in advance, some of
/// which send nothing (no published source; to measure).
const CONNECTIONS_MAX: usize = 8;

/// How long one connection may take to send its request head: 10 s.
const HEAD_WAIT: Duration = Duration::from_secs(10);

/// What the redirect carried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Answer {
    /// The authorization code.
    pub(super) code: String,
    /// The state, which rmcp matches with its request.
    pub(super) state: String,
    /// The authorization server's issuer (RFC 9207), when it sends it.
    pub(super) issuer: Option<String>,
}

/// Why no code came back.
#[derive(Debug)]
pub(super) enum CallbackError {
    /// The authorization server sent an error: the user refused, say.
    Refused(String),
    /// The authorization server says a consent is missing.
    ConsentMissing,
    /// The local address failed.
    Io(std::io::Error),
}

impl CallbackError {
    /// The connector's error for it.
    pub(super) fn into_connect_error(self) -> ConnectError {
        let detail = match self {
            Self::Refused(code) => format!("the authorization server answered {code}"),
            Self::ConsentMissing => "the authorization server says a consent is missing".to_owned(),
            Self::Io(err) => format!("the local address failed: {err}"),
        };
        ConnectError::Failed {
            failure: ConnectionFailure::AuthorizationRefused,
            detail,
        }
    }
}

/// The Microsoft Entra codes of a consent that is missing: not given (65001),
/// declined (65004, which the « need admin approval » page sends back), an
/// administrator's to give (90093, 90094) or to ask one for (90095).
const CONSENT_CODES: [&str; 5] = [
    "AADSTS65001",
    "AADSTS65004",
    "AADSTS90093",
    "AADSTS90094",
    "AADSTS90095",
];

/// The loopback port of one sign-in.
#[derive(Debug)]
pub(super) struct Callback {
    listener: TcpListener,
    /// The same port on `::1`, when the redirect names `localhost`.
    ipv6: Option<TcpListener>,
    port: u16,
    host: &'static str,
}

impl Callback {
    /// Opens a port the system chooses, on 127.0.0.1 only.
    pub(super) async fn bind() -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = listener.local_addr()?.port();
        Ok(Self {
            listener,
            ipv6: None,
            port,
            host: "127.0.0.1",
        })
    }

    /// Opens a port on both loopbacks for a redirect to `localhost`, which a
    /// browser may resolve to either: Microsoft Entra, for the plugin
    /// accounts' sign-in, accepts any port of that name alone. A machine
    /// without IPv6 listens on 127.0.0.1; a port another program holds on
    /// `::1` fails, or the code could go to it.
    pub(super) async fn bind_localhost() -> std::io::Result<Self> {
        let mut callback = Self::bind().await?;
        callback.host = "localhost";
        match TcpListener::bind((Ipv6Addr::LOCALHOST, callback.port)).await {
            Ok(listener) => callback.ipv6 = Some(listener),
            Err(err) if err.kind() == std::io::ErrorKind::AddrInUse => return Err(err),
            Err(err) => tracing::debug!(error = %err, "no IPv6 loopback for the sign-in"),
        }
        Ok(callback)
    }

    /// The redirect address the authorization server sends the answer to.
    pub(super) fn redirect_uri(&self) -> String {
        format!("http://{}:{}{CALLBACK_PATH}", self.host, self.port)
    }

    /// Waits for the redirect, answers the browser with a short page in
    /// `lang`, and closes the port. A request to another path is answered
    /// 404 and the wait goes on. Cancel safe: dropping it closes the port
    /// and every connection.
    pub(super) async fn answer(self, lang: Lang) -> Result<Answer, CallbackError> {
        let mut reads = JoinSet::new();
        loop {
            tokio::select! {
                accepted = accept(&self.listener, self.ipv6.as_ref()), if reads.len() < CONNECTIONS_MAX => {
                    let (stream, _peer) = accepted.map_err(CallbackError::Io)?;
                    reads.spawn(read_one(stream, lang));
                }
                Some(read) = reads.join_next() => {
                    if let Ok(Some(outcome)) = read {
                        return outcome;
                    }
                }
            }
        }
    }
}

/// The next connection on either loopback. Cancel safe, as `accept` is.
async fn accept(
    first: &TcpListener,
    second: Option<&TcpListener>,
) -> std::io::Result<(TcpStream, SocketAddr)> {
    match second {
        Some(second) => tokio::select! {
            accepted = first.accept() => accepted,
            accepted = second.accept() => accepted,
        },
        None => first.accept().await,
    }
}

/// Reads one request: `Some` when it is the redirect, `None` for anything
/// else, answered and closed.
async fn read_one(mut stream: TcpStream, lang: Lang) -> Option<Result<Answer, CallbackError>> {
    let head = tokio::time::timeout(HEAD_WAIT, read_head(&mut stream))
        .await
        .ok()?
        .ok()?;
    let Some(target) = request_target(&head) else {
        respond(&mut stream, "400 Bad Request", "").await;
        return None;
    };
    let Some(outcome) = parse_redirect(&target) else {
        respond(&mut stream, "404 Not Found", "").await;
        return None;
    };
    let page = closing_page(lang, outcome.is_ok());
    respond(&mut stream, "200 OK", &page).await;
    Some(outcome)
}

/// What the page says in `lang` of a sign-in that succeeded or not; its
/// message id if the catalogues lack it, which the tests refuse.
fn closing_page(lang: Lang, signed_in: bool) -> String {
    let id = if signed_in {
        "sign-in-done"
    } else {
        "sign-in-refused"
    };
    texts::say(lang, id, &MessageArgs::new())
}

/// The request's head, up to the empty line, at most [`HEAD_MAX_BYTES`].
async fn read_head(stream: &mut TcpStream) -> std::io::Result<String> {
    let mut head = Vec::new();
    let mut buffer = [0_u8; 1024];
    while !head.windows(4).any(|window| window == b"\r\n\r\n") {
        if head.len() >= HEAD_MAX_BYTES {
            return Err(std::io::Error::other("request head too long"));
        }
        let read = stream.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        head.extend_from_slice(&buffer[..read]);
    }
    Ok(String::from_utf8_lossy_owned(head))
}

/// The target of a `GET` request line, such as `/callback?code=…`.
fn request_target(head: &str) -> Option<String> {
    let line = head.lines().next()?;
    let mut parts = line.split(' ');
    let (Some("GET"), Some(target), Some(version)) = (parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    (version.starts_with("HTTP/") && target.starts_with('/')).then(|| target.to_owned())
}

/// What a request to `target` says: `None` when it is not the redirect,
/// else its code or the authorization server's error.
pub(super) fn parse_redirect(target: &str) -> Option<Result<Answer, CallbackError>> {
    let url = reqwest::Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    if url.path() != CALLBACK_PATH {
        return None;
    }
    let (mut code, mut state, mut issuer, mut error) = (None, None, None, None);
    let mut consent_missing = false;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "code" => code = Some(value.into_owned()),
            "state" => state = Some(value.into_owned()),
            "iss" => issuer = Some(value.into_owned()),
            "error" => error = Some(value.into_owned()),
            // Read for its code only, never kept nor logged.
            "error_description" => {
                consent_missing = CONSENT_CODES.iter().any(|code| value.contains(code));
            }
            _ => {}
        }
    }
    if let Some(error) = error {
        if consent_missing || error == "consent_required" {
            return Some(Err(CallbackError::ConsentMissing));
        }
        // Only RFC 6749's error codes are named, never a text of the
        // server's: it goes to the log.
        let known = [
            "access_denied",
            "invalid_request",
            "unauthorized_client",
            "unsupported_response_type",
            "invalid_scope",
            "server_error",
            "temporarily_unavailable",
        ];
        let named = known
            .iter()
            .find(|known| **known == error)
            .map_or("another error", |known| *known);
        return Some(Err(CallbackError::Refused(named.to_owned())));
    }
    match (code, state) {
        (Some(code), Some(state)) => Some(Ok(Answer {
            code,
            state,
            issuer,
        })),
        _ => Some(Err(CallbackError::Refused(
            "a redirect without its code or state".to_owned(),
        ))),
    }
}

/// Answers with `status` and `text` as a small page, then closes. A write
/// that fails changes nothing: the sign-in is already decided.
async fn respond(stream: &mut TcpStream, status: &str, text: &str) {
    let body = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Jarvis</title></head><body><p>{text}</p></body></html>"
    );
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'\r\nConnection: close\r\n\r\n",
        body.len()
    );
    if let Err(err) = stream.write_all(head.as_bytes()).await {
        tracing::debug!(error = %err, "the sign-in page could not be sent");
        return;
    }
    if let Err(err) = stream.write_all(body.as_bytes()).await {
        tracing::debug!(error = %err, "the sign-in page could not be sent");
        return;
    }
    if let Err(err) = stream.shutdown().await {
        tracing::debug!(error = %err, "the sign-in connection did not close cleanly");
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::Catalogues;

    use super::*;

    #[test]
    fn reads_the_code_the_state_and_the_issuer() {
        let answer = parse_redirect("/callback?code=abc&state=xyz&iss=https%3A%2F%2Fauth.example")
            .expect("the redirect")
            .expect("a code");
        assert_eq!(
            answer,
            Answer {
                code: "abc".to_owned(),
                state: "xyz".to_owned(),
                issuer: Some("https://auth.example".to_owned()),
            }
        );
    }

    #[test]
    fn another_path_is_not_the_redirect() {
        assert!(parse_redirect("/favicon.ico").is_none());
        assert!(parse_redirect("/callbackx?code=a&state=b").is_none());
    }

    #[test]
    fn a_refusal_names_only_a_known_error_code() {
        let refused = parse_redirect("/callback?error=access_denied&state=xyz");
        assert!(
            matches!(refused, Some(Err(CallbackError::Refused(code))) if code == "access_denied")
        );
        let other = parse_redirect("/callback?error=%3Cscript%3E&error_description=secret");
        assert!(
            matches!(other, Some(Err(CallbackError::Refused(code))) if code == "another error")
        );
        let missing = parse_redirect("/callback?code=abc");
        assert!(matches!(missing, Some(Err(CallbackError::Refused(_)))));
    }

    #[test]
    fn a_missing_consent_is_told_apart_from_a_refusal() {
        for target in [
            "/callback?error=consent_required&state=xyz",
            "/callback?error=access_denied&error_description=AADSTS65004%3A+declined&state=xyz",
            "/callback?error=access_denied&error_description=AADSTS90094%3A+admin&state=xyz",
            "/callback?error=access_denied&error_description=AADSTS90095%3A+ask&state=xyz",
        ] {
            let answer = parse_redirect(target);
            assert!(
                matches!(answer, Some(Err(CallbackError::ConsentMissing))),
                "{target}"
            );
        }
    }

    #[test]
    fn only_a_get_request_line_has_a_target() {
        assert_eq!(
            request_target("GET /callback?code=a HTTP/1.1\r\nHost: x\r\n\r\n").as_deref(),
            Some("/callback?code=a")
        );
        assert_eq!(request_target("POST /callback HTTP/1.1\r\n\r\n"), None);
        assert_eq!(request_target("GET http://evil/ HTTP/1.1\r\n\r\n"), None);
    }

    #[tokio::test]
    async fn the_browser_gets_a_page_and_the_wait_gets_the_code() {
        let callback = Callback::bind().await.unwrap();
        let redirect = callback.redirect_uri();
        assert!(redirect.starts_with("http://127.0.0.1:"));
        let waiting = tokio::spawn(callback.answer(Lang::Fr));
        // A stray request first, as a browser asks for its icon.
        let base = redirect.trim_end_matches(CALLBACK_PATH);
        let stray = reqwest::get(format!("{base}/favicon.ico")).await.unwrap();
        assert_eq!(stray.status(), 404);
        let page = reqwest::get(format!("{redirect}?code=c0de&state=s1"))
            .await
            .unwrap();
        assert_eq!(page.status(), 200);
        assert!(page.text().await.unwrap().contains("Connexion faite."));
        let answer = waiting.await.unwrap().unwrap();
        assert_eq!(answer.code, "c0de");
        assert_eq!(answer.state, "s1");
    }

    #[tokio::test]
    async fn a_localhost_redirect_is_heard_on_either_loopback() {
        let loopbacks: [std::net::IpAddr; 2] =
            [Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into()];
        for loopback in loopbacks {
            let callback = Callback::bind_localhost().await.unwrap();
            assert!(callback.redirect_uri().starts_with("http://localhost:"));
            if loopback.is_ipv6() && callback.ipv6.is_none() {
                continue;
            }
            let address = SocketAddr::new(loopback, callback.port);
            let waiting = tokio::spawn(callback.answer(Lang::Fr));
            let mut stream = TcpStream::connect(address).await.unwrap();
            stream
                .write_all(b"GET /callback?code=c0de&state=s1 HTTP/1.1\r\n\r\n")
                .await
                .unwrap();
            assert_eq!(waiting.await.unwrap().unwrap().code, "c0de");
        }
    }

    #[test]
    fn the_closing_page_is_worded_in_every_language() {
        for lang in Lang::ALL {
            let alone = Catalogues::parse([(Lang::En, texts::source(lang))]).unwrap();
            for id in ["sign-in-done", "sign-in-refused"] {
                assert!(alone.has(Lang::En, id), "{lang:?} {id}");
            }
        }
        assert_eq!(
            closing_page(Lang::En, false),
            "Sign-in refused. You can close this page."
        );
    }
}
