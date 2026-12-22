//! Google's MCP servers, signed in to with Jarvis's own Google client
//! (ADR-0121): Google registers no client on its own.

use reqwest::Url;

use super::registered::{RegisteredClient, RegisteredServer};
use crate::known_failure::KnownFailure;
use crate::offered::{Offered, Reworded};

/// Google answers this for an account made without a Gmail address. Read
/// alone, it had the model send the user to look for a setting (JAR-489).
const NO_MAILBOX: KnownFailure = KnownFailure {
    says: "Gmail is not enabled for this Google Account",
    means: "The linked Google account has no Gmail mailbox. No setting to turn on fixes it, and \
         calling again fails the same way. Tell the user to open Fonctions, remove Gmail, click \
         Lier, and choose a Google account that has a Gmail mailbox (an address in @gmail.com).",
};

/// The arguments of a mail the card cannot show: a draft known by its id, a
/// page of HTML, a file as base64.
const UNSHOWN: &[&str] = &["draftId", "htmlBody", "attachments"];

/// Gmail's tools as the model gets them. `reply` names a message and no
/// recipient, so the card could not say who gets the mail: `send_message`
/// answers a mail too, its recipients written. The two `apply_sensitive_…`
/// do what `trash_…` and `mark_…_spam` do, which Google says to prefer. The
/// reading tools say where an id comes from: asked for the last mails, the
/// model loaded `get_thread` alone and asked the user for an id (JAR-488).
const GMAIL: Offered = Offered {
    left_out: &[
        "reply",
        "apply_sensitive_thread_label",
        "apply_sensitive_message_label",
    ],
    reworded: &[
        Reworded {
            tool: "search_threads",
            description: "Finds and lists the user's emails, the latest first. For « my last three \
                emails »: `query` \"in:inbox\", `pageSize` 3. `query` takes Gmail's search words \
                (from:, to:, subject:, is:unread, newer_than:7d). It gives each email's sender, \
                subject, date, extract and ids: often enough to answer.",
            without: &["view", "includeTrash", "pageToken"],
            described: &[(
                "query",
                "Gmail search words, e.g. in:inbox, is:unread, from:paul, subject:invoice, \
                 has:attachment, after:2026/02/01 before:2026/02/06, newer_than:7d, \
                 category:promotions, label:NAME. All must match; OR between two for either.",
            )],
        },
        Reworded {
            tool: "get_thread",
            description: "Reads the whole text of a conversation, by its id. The id comes from \
                search_threads: load and call it first. Never ask the user for an id.",
            without: &["messageFormat"],
            described: &[],
        },
        Reworded {
            tool: "get_message",
            description: "Reads the whole text of one email, by its id. The id comes from \
                search_threads: load and call it first. Never ask the user for an id.",
            without: &["messageFormat"],
            described: &[],
        },
        Reworded {
            tool: "send_message",
            description: "Sends an email now. Write the recipients in `to`, `cc` or `bcc`, the \
                `subject`, and the whole text in `body` (plain text, no Markdown): the user reads \
                them on a card and says yes before it leaves. To answer an email, find it \
                with search_threads, then also give its id in `replyToMessageId` and its sender's \
                address in `to`. To send a draft, read \
                it with get_draft, then write its recipients, subject and text here.",
            without: &["draftId", "htmlBody", "attachments", "replyThreadId"],
            described: &[(
                "replyToMessageId",
                "Only to answer an email the user received: its id, as search_threads gives it. \
                 Leave it out of a new email.",
            )],
        },
        Reworded {
            tool: "forward",
            description: "Forwards an email now, with its attachments, to the recipients in `to`, \
                `cc` or `bcc`. `forwardText` adds a text above it (plain text, no Markdown). The \
                user reads the recipients and the text on a card and says yes before it leaves.",
            without: UNSHOWN,
            described: &[],
        },
    ],
};

/// Agenda's tools as the model gets them. `delete_event` names an event by
/// its id alone: the card could not say which one goes.
const AGENDA: Offered = Offered {
    left_out: &["delete_event"],
    reworded: &[],
};

/// What Jarvis knows of one of Google's servers.
struct GoogleServer {
    origin: &'static str,
    scopes: &'static [&'static str],
    known_failures: &'static [KnownFailure],
    offered: Offered,
}

/// The rights of each server, as Google lists them for its tools
/// (<https://developers.google.com/workspace/guides/configure-mcp-servers>).
/// Each server asks its own: Agenda never asks for the mails.
const SERVERS: [GoogleServer; 2] = [
    GoogleServer {
        origin: "https://calendarmcp.googleapis.com",
        scopes: &[
            "https://www.googleapis.com/auth/calendar.calendarlist.readonly",
            "https://www.googleapis.com/auth/calendar.events.freebusy",
            "https://www.googleapis.com/auth/calendar.events.readonly",
            "https://www.googleapis.com/auth/calendar.events",
        ],
        known_failures: &[],
        offered: AGENDA,
    },
    GoogleServer {
        origin: "https://gmailmcp.googleapis.com",
        scopes: &[
            "https://www.googleapis.com/auth/gmail.readonly",
            "https://www.googleapis.com/auth/gmail.compose",
            "https://www.googleapis.com/auth/gmail.modify",
            "https://www.googleapis.com/auth/gmail.settings.basic",
        ],
        known_failures: &[NO_MAILBOX],
        offered: GMAIL,
    },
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
        .filter_map(|known| {
            Some(RegisteredServer {
                origin: Url::parse(known.origin).ok()?,
                client: client.cloned(),
                scopes: known.scopes.iter().map(|&scope| scope.to_owned()).collect(),
                parameters: PARAMETERS.to_vec(),
                known_failures: known.known_failures,
                offered: known.offered,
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
