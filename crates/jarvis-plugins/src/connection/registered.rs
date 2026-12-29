//! The servers whose authorization server registers no client on its own:
//! Jarvis signs in to them with the client its maintainers registered once,
//! compiled into the official builds and never written in this repository
//! (ADR-0121).

use jarvis_protocol::ConnectionUrl;
use reqwest::Url;

use crate::object_lookup::{ObjectCards, ObjectLookup};
use crate::offered::Offered;
use crate::session::NextEventReader;

use super::account::AccountLookup;

/// An OAuth client registered by hand with an authorization server.
#[derive(Clone, PartialEq, Eq)]
pub struct RegisteredClient {
    /// Its public id.
    pub id: String,
    /// Its secret. A desktop application cannot keep it confidential, but
    /// its publisher forbids it in public code: it is never logged.
    pub secret: String,
}

impl std::fmt::Debug for RegisteredClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegisteredClient").finish_non_exhaustive()
    }
}

/// A server signed in to with a [`RegisteredClient`].
#[derive(Debug, Clone)]
pub struct RegisteredServer {
    /// The server's origin: every MCP endpoint under it signs in this way.
    pub origin: Url,
    /// The client; `None` in a build made without it, which cannot sign in.
    pub client: Option<RegisteredClient>,
    /// The rights to ask, rather than every one the server publishes.
    pub scopes: Vec<String>,
    /// What the authorization server wants on the sign-in page's address
    /// beyond OAuth's own parameters.
    pub parameters: Vec<(&'static str, &'static str)>,
    /// The tools the model gets.
    pub offered: Offered,
    /// How to read the name of an object before the permission card shows.
    pub object_lookup: Option<ObjectLookup>,
    /// How to word the cards of its changes.
    pub cards: Option<ObjectCards>,
    /// How to read the nearest upcoming item without the model.
    pub next_event: Option<NextEventReader>,
    /// Where its provider gives the address of the account signed in to.
    pub account: Option<AccountLookup>,
}

impl RegisteredServer {
    /// Whether `url` is an address of this server.
    pub(super) fn serves(&self, url: &ConnectionUrl) -> bool {
        Url::parse(url.as_str()).is_ok_and(|url| url.origin() == self.origin.origin())
    }

    /// `page`, the sign-in page's address, with this server's parameters.
    /// `None` when it is not an address.
    pub(super) fn sign_in_page(&self, page: &str) -> Option<Url> {
        let mut page = Url::parse(page).ok()?;
        page.query_pairs_mut().extend_pairs(&self.parameters);
        Some(page)
    }
}

#[cfg(test)]
mod tests {
    use super::{ConnectionUrl, Offered, RegisteredClient, RegisteredServer, Url};

    fn server() -> RegisteredServer {
        RegisteredServer {
            origin: Url::parse("https://mail.example").unwrap(),
            client: Some(RegisteredClient {
                id: "client".to_owned(),
                secret: "do-not-log".to_owned(),
            }),
            scopes: vec!["mail.read".to_owned()],
            parameters: vec![("access_type", "offline")],
            offered: Offered::default(),
            object_lookup: None,
            cards: None,
            next_event: None,
            account: None,
        }
    }

    #[test]
    fn a_server_is_known_by_its_whole_origin() {
        let serves = |url: &str| server().serves(&ConnectionUrl::parse(url).unwrap());
        assert!(serves("https://mail.example/mcp/v1"));
        assert!(serves("https://MAIL.example/mcp/v1self"));
        assert!(!serves("https://mail.example.evil.test/mcp/v1"));
        assert!(!serves("https://evil.test/mail.example"));
        assert!(!serves("https://mail.example:8443/mcp/v1"));
    }

    #[test]
    fn the_sign_in_page_keeps_its_own_parameters() {
        let page = server()
            .sign_in_page("https://accounts.example/auth?state=abc")
            .unwrap();
        assert_eq!(page.query(), Some("state=abc&access_type=offline"));
    }

    #[test]
    fn the_secret_is_never_shown() {
        assert!(!format!("{:?}", server()).contains("do-not-log"));
    }
}
