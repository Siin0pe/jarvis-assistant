//! Google's MCP servers, signed in to with Jarvis's own Google client
//! (ADR-0121): Google registers no client on its own.

use reqwest::Url;

use super::registered::{RegisteredClient, RegisteredServer};
use crate::known_failure::KnownFailure;

/// Google answers this for an account made without a Gmail address. Read
/// alone, it had the model send the user to look for a setting (JAR-489).
const NO_MAILBOX: KnownFailure = KnownFailure {
    says: "Gmail is not enabled for this Google Account",
    means: "The linked Google account has no Gmail mailbox. No setting to turn on fixes it, and \
         calling again fails the same way. Tell the user to open Fonctions, remove Gmail, click \
         Lier, and choose a Google account that has a Gmail mailbox (an address in @gmail.com).",
};

/// The rights of each server, as Google lists them for its tools
/// (<https://developers.google.com/workspace/guides/configure-mcp-servers>).
/// Each server asks its own: Agenda never asks for the mails.
const SERVERS: [(&str, &[&str], &[KnownFailure]); 2] = [
    (
        "https://calendarmcp.googleapis.com",
        &[
            "https://www.googleapis.com/auth/calendar.calendarlist.readonly",
            "https://www.googleapis.com/auth/calendar.events.freebusy",
            "https://www.googleapis.com/auth/calendar.events.readonly",
            "https://www.googleapis.com/auth/calendar.events",
        ],
        &[],
    ),
    (
        "https://gmailmcp.googleapis.com",
        &[
            "https://www.googleapis.com/auth/gmail.readonly",
            "https://www.googleapis.com/auth/gmail.compose",
            "https://www.googleapis.com/auth/gmail.modify",
            "https://www.googleapis.com/auth/gmail.settings.basic",
        ],
        &[NO_MAILBOX],
    ),
];

/// Without them Google gives no refresh token to an account that already
/// signed in once, and the user signs in again every hour (the same page,
/// « Repeated hourly sign-in prompts »).
const PARAMETERS: [(&str, &str); 2] = [("access_type", "offline"), ("prompt", "consent")];

/// Google's servers with the client compiled into this build, if any
/// (`JARVIS_GOOGLE_CLIENT_ID` and `JARVIS_GOOGLE_CLIENT_SECRET`, given by
/// the release workflow).
#[must_use]
pub fn google_servers() -> Vec<RegisteredServer> {
    servers(
        client(
            option_env!("JARVIS_GOOGLE_CLIENT_ID"),
            option_env!("JARVIS_GOOGLE_CLIENT_SECRET"),
        )
        .as_ref(),
    )
}

/// The client of an id and a secret, both given. A workflow without the
/// secret sets an empty variable: that is no client.
fn client(id: Option<&str>, secret: Option<&str>) -> Option<RegisteredClient> {
    let given = |value: Option<&str>| value.filter(|value| !value.is_empty()).map(str::to_owned);
    Some(RegisteredClient {
        id: given(id)?,
        secret: given(secret)?,
    })
}

fn servers(client: Option<&RegisteredClient>) -> Vec<RegisteredServer> {
    SERVERS
        .iter()
        .filter_map(|&(origin, scopes, known_failures)| {
            Some(RegisteredServer {
                origin: Url::parse(origin).ok()?,
                client: client.cloned(),
                scopes: scopes.iter().map(|&scope| scope.to_owned()).collect(),
                parameters: PARAMETERS.to_vec(),
                known_failures,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_a_client_or_an_empty_one_is_none() {
        assert!(client(Some("id"), Some("secret")).is_some());
        assert_eq!(client(Some("id"), None), None);
        assert_eq!(client(None, Some("secret")), None);
        assert_eq!(client(Some(""), Some("")), None);
    }

    #[test]
    fn each_server_asks_only_its_own_rights() {
        let servers = servers(None);
        assert_eq!(servers.len(), SERVERS.len());
        for (server, own) in servers.iter().zip(["auth/calendar.", "auth/gmail."]) {
            assert!(server.scopes.iter().all(|scope| scope.contains(own)));
        }
    }
}
