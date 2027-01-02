//! [`ConnectionSearch`]'s service (`connection.search`, ADR-0238): a
//! service's MCP server is looked for in Jarvis's catalogue, then in the
//! public registry, which receives the service's name alone. Each server of
//! the registry is asked in MCP before it is given; the check records no
//! connection, keeps no token, opens no browser and leaves no session.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures::stream::{self, StreamExt};
use jarvis_protocol::{
    ClientRegistration, Command, CommandOutcome, ConnectError, Connection, ConnectionId,
    ConnectionSearch, ConnectionText, ConnectionUrl, FoundServer, KnownServices, McpConnector,
    RegistryEntry, ServerOrigin, ServerRegistry,
};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::connections_tool::{ConnectionFinder, ConnectionLink};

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
    known: Arc<KnownServices>,
    /// Cancels the commands' searches under way, then is replaced.
    commands: Mutex<CancellationToken>,
}

impl std::fmt::Debug for ServerSearch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerSearch").finish_non_exhaustive()
    }
}

impl ServerSearch {
    /// Searches `known` first, then `registry`, and asks its servers through
    /// `connector`.
    #[must_use]
    pub fn new(
        connector: Arc<dyn McpConnector>,
        registry: Arc<dyn ServerRegistry>,
        known: Arc<KnownServices>,
    ) -> Self {
        Self {
            connector,
            registry,
            known,
            commands: Mutex::default(),
        }
    }

    /// Answers `connections.find` of those who hold `link`.
    pub fn answer_tool(search: &Arc<Self>, link: &ConnectionLink) {
        let finder: Arc<dyn ConnectionFinder> = Arc::clone(search) as _;
        link.bind_finder(Arc::downgrade(&finder));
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

    /// The identifiers of the services a search knows: the catalogue's ids
    /// and the official services' names.
    #[must_use]
    pub fn service_ids(&self) -> Vec<String> {
        let catalogue = self
            .known
            .entries()
            .map(|entry| entry.id.as_str().to_owned());
        let official = self
            .known
            .official
            .iter()
            .flat_map(|line| line.names.iter().map(|name| (*name).to_owned()));
        catalogue.chain(official).collect()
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
        let official = self.known.official(name);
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
        let mut candidates: Vec<FoundServer> = Vec::new();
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
            let url = addresses(entry).find(|url| {
                !self.catalogued(url) && official.is_none_or(|line| line.serves(&url.host()))
            });
            if let Some(url) = url
                && !candidates.iter().any(|candidate| candidate.url == url)
            {
                candidates.push(FoundServer {
                    url,
                    publisher,
                    origin: ServerOrigin::Registry,
                    official: official.is_some(),
                });
            }
            if candidates.len() == CHECKED_MAX {
                break;
            }
        }
        // Started together, read in the registry's order until enough
        // answered: the ones still being asked are then dropped.
        let checks: Vec<_> = candidates
            .into_iter()
            .map(|server| self.checked(service, server))
            .collect();
        found(
            stream::iter(checks)
                .buffered(CHECKED_MAX)
                .filter_map(std::future::ready)
                .take(SERVERS_MAX)
                .collect()
                .await,
        )
    }

    /// The catalogue's servers for `service`, `None` when it has none. The
    /// service is its catalogue id or one of its names, never an alias. One
    /// this build cannot sign in to is left out, and the registry is not
    /// asked: anyone else's server of that name is not a substitute.
    fn known(&self, service: &str) -> Option<Vec<FoundServer>> {
        let wanted = name_shaped(service);
        let mut servers = self
            .known
            .servers
            .iter()
            .filter(|known| {
                name_shaped(known.entry.id.as_str()) == wanted
                    || known
                        .entry
                        .name
                        .values()
                        .any(|text| name_shaped(text) == wanted)
            })
            .peekable();
        servers.peek()?;
        Some(
            servers
                .filter(|known| self.connector.can_sign_in(&known.entry.url))
                .map(|known| FoundServer {
                    publisher: known.entry.url.host(),
                    // A copy: the search returns owned results while keeping `self.known`.
                    url: known.entry.url.clone(),
                    origin: ServerOrigin::Catalogue,
                    official: true,
                })
                .collect(),
        )
    }

    /// Whether `url` is on a catalogue server's host. A registry entry there is
    /// left out: Jarvis asks for the sign-in of a registered client before it
    /// sends anything, so the check would not prove the address speaks MCP.
    fn catalogued(&self, url: &ConnectionUrl) -> bool {
        // `host.` is the same host as `host`.
        let host = url.host();
        let host = host.trim_end_matches('.');
        self.known.entries().any(|entry| entry.url.host() == host)
    }

    /// `server`, when it answers.
    async fn checked(&self, service: &ConnectionText, server: FoundServer) -> Option<FoundServer> {
        self.answers(service, &server.url).await.then_some(server)
    }

    /// Whether the server at `url` speaks MCP: it opens a session, or asks
    /// for an account and publishes a sign-in Jarvis can do. Metadata alone
    /// proves nothing: a host publishes it for any path.
    async fn answers(&self, service: &ConnectionText, url: &ConnectionUrl) -> bool {
        // An id of its own: no token is kept under it, none is written.
        let connection = Connection::Online {
            id: ConnectionId::new(Uuid::now_v7().to_string()),
            // Copies: the search keeps the service and the address it probes.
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
                // Not a connection of the user's: no warning.
                tracing::debug!(error = ?err, "a server found did not answer in MCP");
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

#[async_trait]
impl ConnectionFinder for ServerSearch {
    async fn search_service(
        &self,
        service: &ConnectionText,
        cancel: &CancellationToken,
    ) -> ConnectionSearch {
        self.search(service, cancel).await
    }

    fn known_service_ids(&self) -> Vec<String> {
        ServerSearch::service_ids(self)
    }
}

fn found(servers: Vec<FoundServer>) -> ConnectionSearch {
    if servers.is_empty() {
        ConnectionSearch::NotFound
    } else {
        ConnectionSearch::Found { servers }
    }
}

/// `text` as a registry name writes it: lowercase, words joined by a
/// hyphen (« Example Drive » is `example-drive`).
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
