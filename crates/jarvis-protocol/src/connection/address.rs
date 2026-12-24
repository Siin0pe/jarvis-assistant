//! What a connection's name, publisher and address may be: types that
//! cannot hold a value Jarvis would refuse.

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The longest name or publisher of a connection, in characters.
pub const CONNECTION_TEXT_MAX_CHARS: usize = 80;

/// The longest address of a connection, in bytes: the length every browser
/// and server takes (RFC 9110 §4.1 recommends at least 8,000 octets; 2,048
/// is the long-standing limit of the most restrictive clients).
pub const CONNECTION_URL_MAX_BYTES: usize = 2048;

/// Why a text or an address is not one a connection can hold.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConnectionInputError {
    /// Empty once trimmed.
    #[error("the text is empty")]
    Empty,
    /// Longer than [`CONNECTION_TEXT_MAX_CHARS`].
    #[error("the text is longer than {CONNECTION_TEXT_MAX_CHARS} characters")]
    TooLong,
    /// Holds a control character: a line break, a tab.
    #[error("the text holds a control character")]
    Control,
    /// Not an absolute URL.
    #[error("the address is not a URL")]
    NotAUrl,
    /// Longer than [`CONNECTION_URL_MAX_BYTES`].
    #[error("the address is longer than {CONNECTION_URL_MAX_BYTES} bytes")]
    UrlTooLong,
    /// Neither `https` nor `http` on the loopback.
    #[error("the address must use https")]
    NotHttps,
    /// Holds a user name or a password.
    #[error("the address holds a user name or a password")]
    Credentials,
    /// Holds a fragment (`#…`), which a server never receives.
    #[error("the address holds a fragment")]
    Fragment,
}

/// A connection's name or publisher, as the user reads it: trimmed, 1 to
/// [`CONNECTION_TEXT_MAX_CHARS`] characters, no control character.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(export, type = "string")]
pub struct ConnectionText(String);

impl ConnectionText {
    /// `text` trimmed, when it fits.
    ///
    /// # Errors
    ///
    /// A [`ConnectionInputError`] saying what does not fit.
    pub fn new(text: &str) -> Result<Self, ConnectionInputError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(ConnectionInputError::Empty);
        }
        if text.chars().count() > CONNECTION_TEXT_MAX_CHARS {
            return Err(ConnectionInputError::TooLong);
        }
        if text.chars().any(char::is_control) {
            return Err(ConnectionInputError::Control);
        }
        Ok(Self(text.to_owned()))
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ConnectionText {
    type Error = ConnectionInputError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<ConnectionText> for String {
    fn from(text: ConnectionText) -> Self {
        text.0
    }
}

impl fmt::Display for ConnectionText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The address of a connection's MCP endpoint, normalized as the WHATWG URL
/// standard writes it: `https`, or `http` on the loopback only (the MCP
/// specification's authorization asks HTTPS of every endpoint but a local
/// one), with no user name, password or fragment, at most
/// [`CONNECTION_URL_MAX_BYTES`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(export, type = "string")]
pub struct ConnectionUrl(String);

impl ConnectionUrl {
    /// `text` parsed and normalized, when it is an address a connection may
    /// have.
    ///
    /// # Errors
    ///
    /// A [`ConnectionInputError`] saying what does not fit.
    pub fn parse(text: &str) -> Result<Self, ConnectionInputError> {
        let text = text.trim();
        if text.len() > CONNECTION_URL_MAX_BYTES {
            return Err(ConnectionInputError::UrlTooLong);
        }
        let Ok(url) = url::Url::parse(text) else {
            return Err(ConnectionInputError::NotAUrl);
        };
        let loopback = match url.host() {
            Some(url::Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
            Some(url::Host::Ipv4(address)) => address.is_loopback(),
            Some(url::Host::Ipv6(address)) => address.is_loopback(),
            None => return Err(ConnectionInputError::NotAUrl),
        };
        match url.scheme() {
            "https" => {}
            "http" if loopback => {}
            _ => return Err(ConnectionInputError::NotHttps),
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(ConnectionInputError::Credentials);
        }
        if url.fragment().is_some() {
            return Err(ConnectionInputError::Fragment);
        }
        let normalized = String::from(url);
        if normalized.len() > CONNECTION_URL_MAX_BYTES {
            return Err(ConnectionInputError::UrlTooLong);
        }
        Ok(Self(normalized))
    }

    /// The address.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether the address may be an online server found by a search:
    /// `https`, to a domain name of two labels or more that is not one of a
    /// local network's (`localhost`, `localdomain`, `local` of multicast DNS,
    /// `internal`, `lan`, `home.arpa`), never an IP address.
    #[must_use]
    pub fn is_public(&self) -> bool {
        let Ok(url) = url::Url::parse(&self.0) else {
            return false;
        };
        let Some(url::Host::Domain(domain)) = url.host() else {
            return false;
        };
        let domain = domain.trim_end_matches('.');
        let local = matches!(
            domain.rsplit('.').next(),
            Some("localhost" | "localdomain" | "local" | "internal" | "lan")
        ) || domain == "home.arpa"
            || domain.ends_with(".home.arpa");
        url.scheme() == "https" && domain.contains('.') && !local
    }

    /// The server's host, as the address names it: `mcp.example.com`,
    /// `127.0.0.1`, `[::1]`. What a card shows of who serves it: the
    /// address cannot claim another.
    #[must_use]
    pub fn host(&self) -> String {
        url::Url::parse(&self.0)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_default()
    }
}

impl TryFrom<String> for ConnectionUrl {
    type Error = ConnectionInputError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text)
    }
}

impl From<ConnectionUrl> for String {
    fn from(url: ConnectionUrl) -> Self {
        url.0
    }
}

impl fmt::Display for ConnectionUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
