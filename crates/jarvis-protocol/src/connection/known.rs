//! The services Jarvis knows of (ADR-0187): the catalogue's MCP servers and
//! the official registry services whose domain Jarvis checks.
//!
//! These are plain values, never sent on the wire (no `Serialize`, no
//! `Deserialize`, no `Default`): `jarvis-plugins` provides them, the shell
//! shares one value between `ConnectionHost`, `ServerSearch` and
//! `PermissionGate`, and the core reads them without holding provider data
//! itself (ADR-0023).

use super::address::ConnectionUrl;
use super::catalogue::CatalogueEntry;
use super::record::Connection;
use crate::ids::CatalogueId;
use crate::tool::{Localized, ToolLabel};
use crate::verdict::PermissionReason;

/// One MCP server of the catalogue, with its previous address and the other
/// names a search matches for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownServer {
    /// The server as `connection.catalogue` offers it.
    pub entry: CatalogueEntry,
    /// Its previous address (ADR-0104), which a recorded connection may hold
    /// and [`KnownServices::moved`] updates to `entry.url`.
    pub before: Option<ConnectionUrl>,
    /// Other names a search matches for this server, lowercase with words
    /// joined by a hyphen (for example `"drive"`, `"google-mail"`).
    pub also: &'static [&'static str],
    /// The request the full screen offers at rest for this server (ADR-0167).
    pub suggestion: Option<KnownSuggestion>,
    /// The tools of the service whose words and reasons Jarvis knows.
    pub tools: Vec<KnownTool>,
    /// Which arguments name an object by an id only the server gives.
    pub ids: KnownIds,
    /// Whether the service is a mailbox a mail plugin stands in for.
    pub mailbox: bool,
    /// What the model reads once one of its accounts is linked.
    pub linked_note: Option<Localized>,
}

/// What Jarvis knows of one tool of a catalogue service: its words for the
/// user and, where the tool needs another reason than its name gives, why it
/// asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownTool {
    /// The tool's name, as the server lists it.
    pub name: String,
    /// Its short name for the activity, for a change.
    pub label: Option<ToolLabel>,
    /// What was done, for a change; `None` for a lookup.
    pub receipt: Option<Localized>,
    /// Why it asks, when its name alone would not say.
    pub confirm: Option<PermissionReason>,
}

/// The rule of a catalogue service's id arguments: those ending in `Id`,
/// except the fixed ones its declaration names, must come from a tool result
/// (ADR-0112).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownIds {
    /// Whether the rule applies to this service.
    pub required: bool,
    /// The argument names whose value the user may choose freely.
    pub except: Vec<String>,
}

/// The request offered at rest for one tool of a catalogue server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownSuggestion {
    /// The tool it asks for, as the server lists it.
    pub tool: &'static str,
    /// The phrase in English, `SUGGESTION_MAX_CHARS` at most.
    pub en: &'static str,
    /// The phrase in French, under the same limit.
    pub fr: &'static str,
}

/// A service whose official MCP registry entry and serving domain Jarvis
/// knows (ADR-0140).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfficialService {
    /// The names a user gives it, lowercase.
    pub names: &'static [&'static str],
    /// The name of its registry entry, `namespace/name`: the namespace alone
    /// may hold several servers.
    pub entry: &'static str,
    /// The domain its server is on, or a subdomain of it.
    pub domain: &'static str,
}

impl KnownServer {
    /// The tool `name`, when the service declares its words.
    #[must_use]
    pub fn tool(&self, name: &str) -> Option<&KnownTool> {
        self.tools.iter().find(|tool| tool.name == name)
    }
}

impl OfficialService {
    /// Whether `host` is the service's domain or a subdomain of it.
    #[must_use]
    pub fn serves(&self, host: &str) -> bool {
        host.strip_suffix(self.domain)
            .is_some_and(|before| before.is_empty() || before.ends_with('.'))
    }
}

/// The catalogue servers and official registry services Jarvis knows
/// (ADR-0187).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownServices {
    /// The catalogue servers, in the order `connection.catalogue` offers them.
    pub servers: Vec<KnownServer>,
    /// The services whose official registry entry and serving domain are known.
    pub official: Vec<OfficialService>,
}

impl KnownServices {
    /// The catalogue, in the order it is offered (`connection.catalogue`).
    pub fn entries(&self) -> impl Iterator<Item = &CatalogueEntry> {
        self.servers.iter().map(|known| &known.entry)
    }

    /// The catalogue's server at `url`, if it is one. Compares the whole
    /// address, since a server of the catalogue has a lighter permission gate.
    #[must_use]
    pub fn server(&self, url: &ConnectionUrl) -> Option<&KnownServer> {
        self.servers.iter().find(|known| known.entry.url == *url)
    }

    /// The catalogue's server with `id`, if it is one.
    #[must_use]
    pub fn service(&self, id: &CatalogueId) -> Option<&KnownServer> {
        self.servers.iter().find(|known| &known.entry.id == id)
    }

    /// The request offered at rest for `tool` of the server at `url`.
    #[must_use]
    pub fn suggestion(&self, url: &ConnectionUrl, tool: &str) -> Option<Localized> {
        self.servers
            .iter()
            .find(|known| known.entry.url == *url)
            .and_then(|known| known.suggestion)
            .filter(|suggestion| suggestion.tool == tool)
            .map(|suggestion| Localized::en_fr(suggestion.en, suggestion.fr))
    }

    /// `connection` at its server's address of today: the account, its id and
    /// its sign-in stay the same. A local connection is left as it is.
    #[must_use]
    pub fn moved(&self, connection: Connection) -> Connection {
        let Connection::Online {
            id,
            name,
            url,
            publisher,
        } = connection
        else {
            return connection;
        };
        let now = self
            .servers
            .iter()
            .find(|known| known.before.as_ref() == Some(&url))
            // A copy: the connection owns its address, the catalogue keeps its own.
            .map(|known| known.entry.url.clone());
        Connection::Online {
            id,
            name,
            url: now.unwrap_or(url),
            publisher,
        }
    }

    /// The official service matching `service`, whatever its case.
    #[must_use]
    pub fn official(&self, service: &str) -> Option<&OfficialService> {
        let service = service.to_lowercase();
        self.official
            .iter()
            .find(|line| line.names.contains(&service.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CatalogueEntry, CatalogueId, Connection, ConnectionUrl, KnownIds, KnownServer,
        KnownServices, KnownSuggestion, Localized, OfficialService,
    };
    use crate::connection::{
        CatalogueSignIn, ConnectionChange, ConnectionCommand, ConnectionReading, ConnectionText,
    };
    use crate::ids::ConnectionId;

    fn sample() -> KnownServices {
        KnownServices {
            servers: vec![KnownServer {
                entry: CatalogueEntry {
                    id: CatalogueId::new("gmail"),
                    name: Localized::en_fr("Gmail", "Gmail"),
                    connection_name: ConnectionText::new("Gmail").expect("a name"),
                    publisher: ConnectionText::new("Google").expect("a publisher"),
                    url: ConnectionUrl::parse("https://gmailmcp.googleapis.com/mcp/v1")
                        .expect("an address"),
                    reads: vec![ConnectionReading::Mail],
                    changes: vec![ConnectionChange::SendMail],
                    sign_in: CatalogueSignIn::ClientOfJarvis,
                    summary: Localized::en_fr("Your e-mails", "Tes mails"),
                    example: None,
                    icon: crate::connection::ServiceIcon::new("M3 6h18v13H3z").expect("an icon"),
                    link: crate::connection::ServiceLink {
                        title: Localized::en_fr("Link your Gmail mailbox", "Lier ta boîte Gmail"),
                        gives: Localized::en_fr("Read your e-mails", "Lire tes mails"),
                        action: Localized::en_fr("Link my mailbox", "Lier ma boîte"),
                    },
                },
                before: Some(
                    ConnectionUrl::parse("https://gmailmcp.googleapis.com/mcp/v1self")
                        .expect("a previous address"),
                ),
                also: &["google-mail"],
                suggestion: Some(KnownSuggestion {
                    tool: "search_threads",
                    en: "Search my e-mails",
                    fr: "Cherche dans mes e-mails",
                }),
                tools: Vec::new(),
                ids: KnownIds {
                    required: true,
                    except: vec!["calendarId".to_owned(), "colorId".to_owned()],
                },
                mailbox: true,
                linked_note: None,
            }],
            official: vec![OfficialService {
                names: &["notion"],
                entry: "com.notion/mcp",
                domain: "notion.com",
            }],
        }
    }

    #[test]
    fn a_recorded_connection_moves_to_the_address_that_sends() {
        let known = sample();
        let at = |url: &str| Connection::Online {
            id: ConnectionId::new("mail-1"),
            name: ConnectionText::new("Gmail").expect("a name"),
            url: ConnectionUrl::parse(url).expect("an address"),
            publisher: None,
        };
        let now = at("https://gmailmcp.googleapis.com/mcp/v1");
        assert_eq!(
            known.moved(at("https://gmailmcp.googleapis.com/mcp/v1self")),
            now
        );
        assert_eq!(known.moved(now.clone()), now);
        let other = at("https://mcp.example.com/mcp/v1self");
        assert_eq!(known.moved(other.clone()), other);
        let local = Connection::Local {
            id: ConnectionId::new("local-1"),
            name: ConnectionText::new("Notes").expect("a name"),
            command: ConnectionCommand::new("npx").expect("a command"),
            args: Vec::new(),
            env: Vec::new(),
        };
        assert_eq!(known.moved(local.clone()), local);
    }

    #[test]
    fn a_server_is_the_catalogues_by_its_whole_address() {
        let known = sample();
        let at = |url: &str| known.server(&ConnectionUrl::parse(url).expect("an address"));
        for entry in known.entries() {
            assert_eq!(
                known
                    .server(&entry.url)
                    .map(|server| server.entry.id.clone()),
                Some(entry.id.clone())
            );
        }
        assert_eq!(at("https://gmailmcp.googleapis.com/mcp/v2"), None);
        assert_eq!(at("https://gmailmcp.googleapis.com/mcp/v1self"), None);
        assert_eq!(at("https://mcp.example.com/mcp/v1"), None);
        assert_eq!(
            at("https://gmailmcp.googleapis.com.example.com/mcp/v1"),
            None
        );
    }

    #[test]
    fn a_suggestion_belongs_to_one_tool_at_the_servers_address() {
        let known = sample();
        let at = |url: &str, tool: &str| {
            known.suggestion(&ConnectionUrl::parse(url).expect("an address"), tool)
        };
        let gmail = "https://gmailmcp.googleapis.com/mcp/v1";
        assert_eq!(
            at(gmail, "search_threads"),
            Some(Localized::en_fr(
                "Search my e-mails",
                "Cherche dans mes e-mails"
            ))
        );
        assert_eq!(at(gmail, "get_thread"), None);
        assert_eq!(at("https://mcp.example.com/mcp/v1", "search_threads"), None);
    }

    #[test]
    fn a_service_is_served_by_its_domain_or_a_subdomain_only() {
        let known = sample();
        let notion = known.official("Notion").expect("listed");
        assert!(notion.serves("notion.com"));
        assert!(notion.serves("mcp.notion.com"));
        for host in ["notion.vercel.app", "evilnotion.com", "notion.com.evil.net"] {
            assert!(!notion.serves(host), "{host}");
        }
        assert_eq!(known.official("notion-mcp"), None);
    }
}
