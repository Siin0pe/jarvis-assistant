//! [`ConnectionSearch`]'s service (`connection.search`, ADR-0140): a
//! service's MCP server is looked for in Jarvis's catalogue, then in the
//! public registry, which receives the service's name alone. Each server of
//! the registry is asked in MCP before it is given; the check records no
//! connection, keeps no token, opens no browser and leaves no session.

use std::sync::Arc;
use std::time::Duration;

use futures::future::join_all;
use jarvis_protocol::{
    ClientRegistration, Command, CommandOutcome, ConnectError, Connection, ConnectionId,
    ConnectionSearch, ConnectionText, ConnectionUrl, FoundServer, McpConnector, RegistryEntry,
    ServerOrigin, ServerRegistry,
};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{catalogue, official, run};

/// How long one server of the registry has to answer in MCP, the sign-in
/// page's reading included: with the registry's 8 s, under a tool's 30 s
/// (spec §6.2, `docs/rules/numbers.md`).
const VERIFY_TIMEOUT: Duration = Duration::from_secs(20);

/// How long closing the session a server opened may take; past it, the
/// session is dropped, which cancels it.
const STOP_TIMEOUT: Duration = Duration::from_secs(1);

/// How many servers a search gives at most.
const SERVERS_MAX: usize = 3;

/// How many of the registry's servers are asked at once, so that dead
/// entries listed first do not hide the live ones.
const CHECKED_MAX: usize = 10;

/// The shortest name the registry searches for.
const QUERY_MIN_CHARS: usize = 3;

/// Looks for services' MCP servers.
pub struct ServerSearch {
    connector: Arc<dyn McpConnector>,
    registry: Arc<dyn ServerRegistry>,
    /// Cancels the commands' searches under way, then is replaced.
    commands: Mutex<CancellationToken>,
}

impl std::fmt::Debug for ServerSearch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerSearch").finish_non_exhaustive()
    }
}

/// A server of the registry that passed the sorting rules, not asked yet.
struct Candidate {
    url: ConnectionUrl,
    publisher: String,
}

impl ServerSearch {
    /// Searches `registry`, and asks its servers through `connector`.
    #[must_use]
    pub fn new(connector: Arc<dyn McpConnector>, registry: Arc<dyn ServerRegistry>) -> Self {
        Self {
            connector,
            registry,
            commands: Mutex::default(),
        }
    }

    /// The servers of `service`, until `cancel` fires.
    pub async fn search(
        &self,
        service: &ConnectionText,
        cancel: &CancellationToken,
    ) -> ConnectionSearch {
        cancel
            .run_until_cancelled(self.find(service))
            .await
            .unwrap_or(ConnectionSearch::Cancelled)
    }

    /// Handles `connection.search` and `connection.search_cancel`; gives any
    /// other command back.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not the search's.
    pub async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        Ok(match command {
            Command::ConnectionSearch { service } => {
                let cancel = self.commands.lock().child_token();
                CommandOutcome::ConnectionSearch {
                    search: self.search(&service, &cancel).await,
                }
            }
            Command::ConnectionSearchCancel => {
                std::mem::take(&mut *self.commands.lock()).cancel();
                CommandOutcome::Accepted
            }
            other => return Err(other),
        })
    }

    async fn find(&self, service: &ConnectionText) -> ConnectionSearch {
        if let Some(known) = self.known(service.as_str()) {
            return found(known);
        }
        let name = service.as_str();
        let official = official::of(name);
        // A listed service is asked by its entry's name, never by the word.
        let query = official.map_or_else(|| name_shaped(name), |line| line.entry.to_owned());
        if query.chars().count() < QUERY_MIN_CHARS {
            return ConnectionSearch::NotFound;
        }
        let entries = match self.registry.search(&query).await {
            Ok(entries) => entries,
            Err(err) => {
                tracing::warn!(error = %err, "the registry of MCP servers gave no list");
                return ConnectionSearch::RegistryUnreachable;
            }
        };
        let mut candidates: Vec<Candidate> = Vec::new();
        for entry in entries.iter().filter(|entry| entry.active) {
            let Some((namespace, short_name)) = entry.name.split_once('/') else {
                continue;
            };
            let wanted = match official {
                Some(line) => entry.name == line.entry,
                None => named(entry, short_name, name),
            };
            let Some(publisher) = publisher(namespace).filter(|_publisher| wanted) else {
                continue;
            };
            let url =
                addresses(entry).find(|url| official.is_none_or(|line| line.serves(&url.host())));
            if let Some(url) = url
                && !candidates.iter().any(|candidate| candidate.url == url)
            {
                candidates.push(Candidate { url, publisher });
            }
            if candidates.len() == CHECKED_MAX {
                break;
            }
        }
        let answers = join_all(
            candidates
                .iter()
                .map(|candidate| self.answers(service, &candidate.url)),
        )
        .await;
        found(
            candidates
                .into_iter()
                .zip(answers)
                .filter(|(_candidate, answers)| *answers)
                .take(SERVERS_MAX)
                .map(|(candidate, _answers)| FoundServer {
                    url: candidate.url,
                    publisher: candidate.publisher,
                    origin: ServerOrigin::Registry,
                    official: official.is_some(),
                })
                .collect(),
        )
    }

    /// The catalogue's servers for `service`, `None` when it has none. One
    /// this build cannot sign in to is left out, and the registry is not
    /// asked: anyone else's server of that name is not a substitute.
    fn known(&self, service: &str) -> Option<Vec<FoundServer>> {
        let wanted = service.to_lowercase();
        let entries: Vec<_> = catalogue::entries()
            .into_iter()
            .filter(|entry| {
                entry.name.as_str().to_lowercase() == wanted
                    || other_names(entry.id).contains(&wanted.as_str())
            })
            .collect();
        (!entries.is_empty()).then(|| {
            entries
                .into_iter()
                .filter(|entry| self.connector.can_sign_in(&entry.url))
                .map(|entry| FoundServer {
                    publisher: entry.url.host(),
                    url: entry.url,
                    origin: ServerOrigin::Catalogue,
                    official: true,
                })
                .collect()
        })
    }

    /// Whether the server at `url` speaks MCP: it opens a session, or asks
    /// for an account and publishes a sign-in Jarvis can do. Metadata alone
    /// proves nothing: a host publishes it for any path.
    async fn answers(&self, service: &ConnectionText, url: &ConnectionUrl) -> bool {
        // An id of its own: no token is kept under it, none is written.
        let connection = Connection {
            id: ConnectionId::new(Uuid::now_v7().to_string()),
            name: service.clone(),
            url: url.clone(),
            publisher: None,
        };
        let check = async {
            match self.connector.connect(&connection).await {
                Ok(session) => Ok((true, Some(session))),
                Err(ConnectError::AuthorizationRequired) => {
                    self.connector.inspect(url).await.map(|metadata| {
                        let can_sign_in = metadata.authorization.is_some_and(|sign_in| {
                            sign_in.registration != ClientRegistration::Unsupported
                        });
                        (can_sign_in, None)
                    })
                }
                Err(err) => Err(err),
            }
        };
        let (answers, session) = match tokio::time::timeout(VERIFY_TIMEOUT, check).await {
            Ok(Ok(checked)) => checked,
            Ok(Err(err)) => {
                run::log_failure(&err, "verify");
                return false;
            }
            Err(_elapsed) => return false,
        };
        if let Some(session) = session
            && tokio::time::timeout(STOP_TIMEOUT, session.stop())
                .await
                .is_err()
        {
            tracing::debug!("a checked server's session did not close in time");
        }
        answers
    }
}

fn found(servers: Vec<FoundServer>) -> ConnectionSearch {
    if servers.is_empty() {
        ConnectionSearch::NotFound
    } else {
        ConnectionSearch::Found { servers }
    }
}

/// What a catalogue server is also called.
const fn other_names(id: jarvis_protocol::CatalogueId) -> &'static [&'static str] {
    match id {
        jarvis_protocol::CatalogueId::GoogleCalendar => &["google calendar"],
        jarvis_protocol::CatalogueId::Gmail => &[],
    }
}

/// `text` as a registry name writes it: lowercase, words joined by a
/// hyphen (« Google Drive » is `google-drive`).
fn name_shaped(text: &str) -> String {
    text.to_lowercase()
        .split([' ', '_', '-'])
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Whether an unlisted `service` is what `entry` says it is: its title, or
/// the end of its name, is exactly it.
fn named(entry: &RegistryEntry, short_name: &str, service: &str) -> bool {
    let service = name_shaped(service);
    name_shaped(short_name) == service
        || entry
            .title
            .as_ref()
            .is_some_and(|title| name_shaped(title) == service)
}

/// A namespace read back as the domain that publishes it (`com.notion` is
/// `notion.com`); `None` for one that is not written as a domain.
fn publisher(namespace: &str) -> Option<String> {
    let written_as_domain = namespace
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-');
    let labels: Vec<&str> = namespace.rsplit('.').collect();
    written_as_domain.then(|| labels.join("."))
}

/// The addresses of `entry` Jarvis may reach: Streamable HTTP, public
/// `https`, nothing left to fill in, no header to provide.
fn addresses(entry: &RegistryEntry) -> impl Iterator<Item = ConnectionUrl> {
    entry
        .remotes
        .iter()
        .filter(|remote| {
            remote.streamable_http && !remote.needs_header && !remote.url.contains('{')
        })
        .filter_map(|remote| ConnectionUrl::parse(&remote.url).ok())
        .filter(ConnectionUrl::is_public)
}

#[cfg(test)]
mod tests;
