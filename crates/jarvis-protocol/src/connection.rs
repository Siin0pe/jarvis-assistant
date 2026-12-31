//! The connections (ADR-0102, ADR-0181): MCP servers online that Jarvis
//! reaches over Streamable HTTP and signs in to with the authorization of the
//! MCP specification (OAuth 2.1), or local MCP servers the user added as a
//! program over stdio.
//!
//! A connection is the user's data: its name and address or program are
//! recorded in `config.toml`, its tokens and environment variable values in
//! the system credential store. Its tools go through the same permission gate
//! as a plugin's, and what they return is text from outside (ADR-0030).

use icu_properties::CodePointSetData;
use icu_properties::props::DefaultIgnorableCodePoint;

use crate::ids::{ConnectionId, PluginId};

mod account;
mod address;
pub mod agenda;
mod arguments;
mod catalogue;
pub mod docs;
pub mod gmail;
mod known;
mod ports;
mod record;
mod search;
pub mod sheets;
pub mod slides;

pub use crate::ids::CatalogueId;
pub use account::{
    ACCOUNT_ADDRESS_MAX_CHARS, AccountAddress, AccountInfo, AccountState, AccountToken,
    PluginAccounts, PluginTokens,
};
pub use address::{
    CONNECTION_ENV_MAX, CONNECTION_ENV_VALUE_MAX_CHARS, CONNECTION_PROGRAM_MAX_BYTES,
    CONNECTION_TEXT_MAX_CHARS, CONNECTION_URL_MAX_BYTES, ConnectionArgument, ConnectionCommand,
    ConnectionEnvName, ConnectionEnvValue, ConnectionEnvVariable, ConnectionInputError,
    ConnectionText, ConnectionUrl, validate_local,
};
pub use catalogue::{
    CatalogueEntry, CatalogueSignIn, ConnectionChange, ConnectionReading, SERVICE_ICON_MAX_CHARS,
    ServiceIcon, ServiceLink,
};
pub use known::{
    KnownIds, KnownServer, KnownServices, KnownSuggestion, KnownTool, OfficialService,
};
pub use ports::{
    AccountConnector, ConnectError, ConnectionConsent, ConnectionSecret, ConnectionStore,
    ConnectionVault, McpConnector,
};
pub use record::{
    ClientRegistration, Connection, ConnectionAuthorization, ConnectionFailure, ConnectionInfo,
    ConnectionMetadata, ConnectionState, ConnectionTool,
};
pub use search::{
    ConnectionCard, ConnectionSearch, FoundServer, RegistryEntry, RegistryError, RegistryRemote,
    ServerOrigin, ServerRegistry,
};

/// What starts the plugin id that owns a connection's tools in the engine
/// (`mcp:<connection id>`). A built-in plugin's id never holds a colon, so
/// the two never meet.
pub const CONNECTION_OWNER_PREFIX: &str = "mcp:";

/// Whether `ch` changes the reading order of the text around it on screen, so
/// that a card would show something else than what is written.
#[must_use]
pub fn reorders_text(ch: char) -> bool {
    matches!(ch, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Whether `ch` is a Unicode `Default_Ignorable_Code_Point`, drawn as nothing.
#[must_use]
pub fn is_invisible(ch: char) -> bool {
    CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(ch)
}

/// `raw` on one line and without reordering characters, trimmed, or `None`
/// when it holds no visible character: a name a server gives an object for
/// the permission card (ADR-0112, ADR-0145).
#[must_use]
pub fn cleaned(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}') || reorders_text(ch) {
                ' '
            } else {
                ch
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    // Braille Pattern Blank (U+2800) is drawn empty even though Unicode does
    // not classify it as Default_Ignorable.
    let visible = |ch: char| !ch.is_whitespace() && !is_invisible(ch) && ch != '\u{2800}';
    trimmed.chars().any(visible).then(|| trimmed.to_owned())
}

impl ConnectionId {
    /// The plugin id that owns this connection's tools in the engine, the
    /// permission gate and the tool calls.
    #[must_use]
    pub fn owner(&self) -> PluginId {
        PluginId::new(format!("{CONNECTION_OWNER_PREFIX}{}", self.as_str()))
    }
}

#[cfg(test)]
mod tests;
