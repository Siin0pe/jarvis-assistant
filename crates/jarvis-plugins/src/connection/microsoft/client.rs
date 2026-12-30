//! Jarvis's Microsoft client and the addresses it signs in and reads at.

use reqwest::Url;

/// Where a personal Microsoft account signs in and is read: `/consumers`, as
/// `/common` refuses its first refresh (`docs/research/connections.md`).
const AUTHORIZE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
/// Where its codes and refresh tokens are exchanged.
const TOKEN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
/// Microsoft Graph, its path ending with a slash so that a join stays under it.
const GRAPH: &str = "https://graph.microsoft.com/v1.0/";

/// The Microsoft application Jarvis's maintainers registered, a public client
/// with no secret, and the addresses it talks to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicrosoftClient {
    /// The application's id; `None` in a build made without it, which cannot
    /// sign in.
    pub id: Option<String>,
    /// The authorization endpoint.
    pub authorize: Url,
    /// The token endpoint.
    pub token: Url,
    /// Microsoft Graph's base address.
    pub graph: Url,
}

impl MicrosoftClient {
    /// The client of `id` at Microsoft's addresses. A workflow without the
    /// secret sets an empty variable: that is no client. `None` only if one of
    /// the addresses written here cannot be read, which a test refuses.
    #[must_use]
    pub fn new(id: Option<&str>) -> Option<Self> {
        Some(Self {
            id: id.filter(|id| !id.is_empty()).map(str::to_owned),
            authorize: Url::parse(AUTHORIZE).ok()?,
            token: Url::parse(TOKEN).ok()?,
            graph: Url::parse(GRAPH).ok()?,
        })
    }
}

/// The client compiled into this build, if any (`JARVIS_MICROSOFT_CLIENT_ID`,
/// given by the release workflow).
#[must_use]
pub fn microsoft_client() -> Option<MicrosoftClient> {
    MicrosoftClient::new(option_env!("JARVIS_MICROSOFT_CLIENT_ID"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_personal_account_signs_in_at_consumers_and_an_empty_id_is_no_client() {
        let client = MicrosoftClient::new(Some("app-id")).unwrap();
        assert_eq!(client.id.as_deref(), Some("app-id"));
        assert!(client.authorize.path().starts_with("/consumers/"));
        assert!(client.token.path().starts_with("/consumers/"));
        assert_eq!(
            client.graph.join("me/messages").unwrap().as_str(),
            jarvis_protocol::connection::outlook::MAILBOX_URL
        );
        assert_eq!(
            client.graph.join("me/events").unwrap().as_str(),
            jarvis_protocol::connection::outlook::CALENDAR_URL
        );
        assert_eq!(MicrosoftClient::new(Some("")).unwrap().id, None);
        assert_eq!(MicrosoftClient::new(None).unwrap().id, None);
    }
}
