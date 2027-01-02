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

/// The longest program and arguments of a local MCP server together, in
/// bytes: the same bound as a connection's address.
pub const CONNECTION_PROGRAM_MAX_BYTES: usize = 2048;

/// The most environment variables a local MCP server may be given.
pub const CONNECTION_ENV_MAX: usize = 32;

/// The longest value of one of those variables, in characters: the Windows
/// Credential Manager keeps 2,560 bytes, 1,280 UTF-16 characters.
pub const CONNECTION_ENV_VALUE_MAX_CHARS: usize = 1280;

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
    /// Holds an invisible character, or one that changes the reading order.
    #[error("the text holds an invisible character or one that changes the reading order")]
    Hidden,
    /// The program and its arguments are longer than
    /// [`CONNECTION_PROGRAM_MAX_BYTES`].
    #[error("the program and its arguments are longer than {CONNECTION_PROGRAM_MAX_BYTES} bytes")]
    ProgramTooLong,
    /// A variable's name is not letters, digits and underscores, starting
    /// with a letter or an underscore.
    #[error("the variable name must be letters, digits and underscores, not starting with a digit")]
    BadEnvName,
    /// The icon is not SVG path data.
    #[error("the icon is not an SVG path")]
    BadIcon,
    /// A variable's value is longer than [`CONNECTION_ENV_VALUE_MAX_CHARS`].
    #[error("a variable value is longer than {CONNECTION_ENV_VALUE_MAX_CHARS} characters")]
    EnvValueTooLong,
    /// More than [`CONNECTION_ENV_MAX`] variables.
    #[error("more than {CONNECTION_ENV_MAX} variables")]
    TooManyEnv,
    /// Two variables have the same name.
    #[error("a variable is named twice")]
    DuplicateEnv,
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
        // A copy of the checked slice: the callers lend it.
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

/// The program of a local MCP server: a name looked up in `PATH`, or a path.
/// Trimmed, not empty, no control, invisible or reordering character, at most
/// [`CONNECTION_PROGRAM_MAX_BYTES`] with its arguments.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(export, type = "string")]
pub struct ConnectionCommand(String);

impl ConnectionCommand {
    /// `text` read as a local program.
    ///
    /// # Errors
    ///
    /// A [`ConnectionInputError`] saying what does not fit.
    pub fn new(text: &str) -> Result<Self, ConnectionInputError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(ConnectionInputError::Empty);
        }
        if text.len() > CONNECTION_PROGRAM_MAX_BYTES {
            return Err(ConnectionInputError::ProgramTooLong);
        }
        if text.chars().any(char::is_control) {
            return Err(ConnectionInputError::Control);
        }
        if hidden(text) {
            return Err(ConnectionInputError::Hidden);
        }
        // A copy of the checked slice: the callers lend it.
        Ok(Self(text.to_owned()))
    }

    /// The program.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ConnectionCommand {
    type Error = ConnectionInputError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<ConnectionCommand> for String {
    fn from(command: ConnectionCommand) -> Self {
        command.0
    }
}

impl fmt::Display for ConnectionCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One argument of a local MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(export, type = "string")]
pub struct ConnectionArgument(String);

impl ConnectionArgument {
    /// `text` read as an argument.
    ///
    /// # Errors
    ///
    /// A [`ConnectionInputError`] saying what does not fit.
    pub fn new(text: &str) -> Result<Self, ConnectionInputError> {
        if text.len() > CONNECTION_PROGRAM_MAX_BYTES {
            return Err(ConnectionInputError::ProgramTooLong);
        }
        let disallowed_control = text
            .chars()
            .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t'));
        if disallowed_control {
            return Err(ConnectionInputError::Control);
        }
        if hidden(text) {
            return Err(ConnectionInputError::Hidden);
        }
        // A copy of the checked slice: the callers lend it.
        Ok(Self(text.to_owned()))
    }

    /// The argument.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ConnectionArgument {
    type Error = ConnectionInputError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<ConnectionArgument> for String {
    fn from(argument: ConnectionArgument) -> Self {
        argument.0
    }
}

impl fmt::Display for ConnectionArgument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The name of an environment variable a local MCP server gets: letters,
/// digits and underscores, starting with a letter or an underscore.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(export, type = "string")]
pub struct ConnectionEnvName(String);

impl ConnectionEnvName {
    /// `text` read as a variable's name.
    ///
    /// # Errors
    ///
    /// [`ConnectionInputError::BadEnvName`] when it is not one.
    pub fn new(text: &str) -> Result<Self, ConnectionInputError> {
        let mut chars = text.chars();
        let starts = chars
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_');
        if !starts || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
            return Err(ConnectionInputError::BadEnvName);
        }
        // A copy of the checked slice: the callers lend it.
        Ok(Self(text.to_owned()))
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ConnectionEnvName {
    type Error = ConnectionInputError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<ConnectionEnvName> for String {
    fn from(name: ConnectionEnvName) -> Self {
        name.0
    }
}

impl fmt::Display for ConnectionEnvName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The value of a local MCP server's environment variable: kept in the
/// credential store, never in `config.toml`, at most
/// [`CONNECTION_ENV_VALUE_MAX_CHARS`] characters.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(export, type = "string")]
pub struct ConnectionEnvValue(String);

impl ConnectionEnvValue {
    /// `text` read as a variable's value.
    ///
    /// # Errors
    ///
    /// A [`ConnectionInputError`] saying what does not fit.
    pub fn new(text: &str) -> Result<Self, ConnectionInputError> {
        if text.encode_utf16().count() > CONNECTION_ENV_VALUE_MAX_CHARS {
            return Err(ConnectionInputError::EnvValueTooLong);
        }
        if text.contains('\0') {
            return Err(ConnectionInputError::Control);
        }
        // A copy of the checked slice: the callers lend it.
        Ok(Self(text.to_owned()))
    }

    /// The value.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ConnectionEnvValue {
    type Error = ConnectionInputError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<ConnectionEnvValue> for String {
    fn from(value: ConnectionEnvValue) -> Self {
        value.0
    }
}

impl fmt::Debug for ConnectionEnvValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConnectionEnvValue(<redacted>)")
    }
}

/// One environment variable a user gives a local MCP server: its name goes to
/// `config.toml`, its value to the credential store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ConnectionEnvVariable {
    /// The variable's name.
    pub name: ConnectionEnvName,
    /// Its value.
    pub value: ConnectionEnvValue,
}

/// Whether `text` holds an invisible character, or one that changes the
/// reading order. Emoji joiners and variation selectors pass.
fn hidden(text: &str) -> bool {
    text.chars().any(|ch| {
        super::reorders_text(ch)
            || (super::is_invisible(ch)
                && !matches!(ch, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}'))
    })
}

/// Checks what a local connection's program, arguments and variable names
/// must hold together: at most [`CONNECTION_PROGRAM_MAX_BYTES`] for the
/// program and arguments, at most [`CONNECTION_ENV_MAX`] variables, each
/// named once.
///
/// # Errors
///
/// A [`ConnectionInputError`] saying what does not fit.
pub fn validate_local(
    command: &ConnectionCommand,
    args: &[ConnectionArgument],
    env: &[ConnectionEnvName],
) -> Result<(), ConnectionInputError> {
    let bytes = args.iter().fold(command.as_str().len(), |total, arg| {
        total.saturating_add(arg.as_str().len())
    });
    if bytes > CONNECTION_PROGRAM_MAX_BYTES {
        return Err(ConnectionInputError::ProgramTooLong);
    }
    if env.len() > CONNECTION_ENV_MAX {
        return Err(ConnectionInputError::TooManyEnv);
    }
    for (index, name) in env.iter().enumerate() {
        if env[..index].contains(name) {
            return Err(ConnectionInputError::DuplicateEnv);
        }
    }
    Ok(())
}
