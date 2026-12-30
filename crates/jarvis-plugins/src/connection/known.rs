//! The catalogue (ADR-0104, ADR-0187): the services online Jarvis knows,
//! offered in this order: Google Agenda, Gmail, Google Drive, Google Sheets,
//! Google Docs, Google Slides, then Outlook and Agenda Outlook, which are no
//! MCP servers but Microsoft Graph (ADR-0189), together with the official
//! registry services (`official.rs`).
//!
//! Each of Google's addresses is its whole endpoint (`/mcp/v1`), whose sending tools
//! ask an approval: Jarvis's own card gives it (ADR-0122). A connection
//! recorded with the older address, which cannot send, moves to it
//! ([`KnownServices::moved`]). What an entry reads and changes is the tools
//! the model gets.

use jarvis_protocol::connection::{agenda, gmail, outlook};
use jarvis_protocol::{
    CatalogueEntry, CatalogueId, CatalogueSignIn, ConnectionChange, ConnectionInputError,
    ConnectionReading, ConnectionText, ConnectionUrl, KnownServer, KnownServices, KnownSuggestion,
};

mod official;

/// A server of the catalogue, as written here.
struct Known {
    id: CatalogueId,
    name: &'static str,
    publisher: &'static str,
    url: &'static str,
    /// Its address before (ADR-0104), which a recorded connection may have.
    before: Option<&'static str>,
    /// Other names a search matches for this server, lowercase with words
    /// joined by a hyphen.
    also: &'static [&'static str],
    reads: &'static [ConnectionReading],
    changes: &'static [ConnectionChange],
    sign_in: CatalogueSignIn,
    /// The request the full screen offers at rest (ADR-0167).
    suggestion: Option<KnownSuggestion>,
}

/// The servers, in the order they are offered.
const KNOWN: [Known; 8] = [
    // https://developers.google.com/workspace/guides/mcp-server-tools:
    // get_event, list_calendars, list_events, search_events, suggest_time;
    // create_event, update_event, respond_to_event.
    Known {
        id: CatalogueId::GoogleCalendar,
        name: "Google Agenda",
        publisher: "Google",
        url: "https://calendarmcp.googleapis.com/mcp/v1",
        before: Some("https://calendarmcp.googleapis.com/mcp/v1self"),
        also: &["google-calendar"],
        reads: &[
            ConnectionReading::Events,
            ConnectionReading::Calendars,
            ConnectionReading::FreeTime,
        ],
        changes: &[
            ConnectionChange::CreateEvents,
            ConnectionChange::UpdateEvents,
            ConnectionChange::AnswerInvitations,
        ],
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: Some(KnownSuggestion {
            tool: agenda::LIST_EVENTS,
            en: "What's on my calendar?",
            fr: "Qu'est-ce que j'ai de prévu ?",
        }),
    },
    // The same page: get_message, get_thread, search_threads, get_draft,
    // list_drafts, list_labels, list_filters; create_draft, update_draft,
    // send_message, forward,
    // the label tools, create_filter, the spam tools, the trash tools.
    Known {
        id: CatalogueId::Gmail,
        name: "Gmail",
        publisher: "Google",
        url: "https://gmailmcp.googleapis.com/mcp/v1",
        before: Some("https://gmailmcp.googleapis.com/mcp/v1self"),
        also: &["google-mail"],
        reads: &[
            ConnectionReading::Mail,
            ConnectionReading::Drafts,
            ConnectionReading::Labels,
            ConnectionReading::Filters,
        ],
        changes: &[
            ConnectionChange::WriteDrafts,
            ConnectionChange::SendMail,
            ConnectionChange::LabelMail,
            ConnectionChange::CreateFilters,
            ConnectionChange::MarkSpam,
            ConnectionChange::TrashMail,
        ],
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: Some(KnownSuggestion {
            tool: gmail::SEARCH_THREADS,
            en: "Search my e-mails",
            fr: "Cherche dans mes e-mails",
        }),
    },
    // The same page (ADR-0145): search_files, list_recent_files,
    // get_file_metadata, read_file_content; create_file, copy_file,
    // update_file, share_file, trash_file.
    Known {
        id: CatalogueId::GoogleDrive,
        name: "Google Drive",
        publisher: "Google",
        url: "https://drivemcp.googleapis.com/mcp/v1",
        before: None,
        also: &["drive"],
        reads: &[ConnectionReading::Files],
        changes: &[
            ConnectionChange::CreateFiles,
            ConnectionChange::UpdateFiles,
            ConnectionChange::ShareFiles,
            ConnectionChange::TrashFiles,
        ],
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: None,
    },
    // The same page (ADR-0146): get_spreadsheet, get_values;
    // append_values, update_values, update_formulas, batch_clear_values.
    Known {
        id: CatalogueId::GoogleSheets,
        name: "Google Sheets",
        publisher: "Google",
        url: "https://sheetsmcp.googleapis.com/mcp/v1",
        before: None,
        also: &["sheets"],
        reads: &[ConnectionReading::Spreadsheets],
        changes: &[
            ConnectionChange::AppendRows,
            ConnectionChange::WriteCells,
            ConnectionChange::WriteFormulas,
            ConnectionChange::ClearCells,
        ],
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: None,
    },
    // The same page (ADR-0148): read_doc; append_to_doc, replace_in_doc
    // (translated to update_doc right before sending).
    Known {
        id: CatalogueId::GoogleDocs,
        name: "Google Docs",
        publisher: "Google",
        url: "https://docsmcp.googleapis.com/mcp/v1",
        before: None,
        also: &["docs"],
        reads: &[ConnectionReading::Documents],
        changes: &[
            ConnectionChange::AppendToDocuments,
            ConnectionChange::ReplaceInDocuments,
        ],
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: None,
    },
    // The same page (ADR-0148): read_presentation, read_slide_page;
    // replace_in_slides, add_slide (translated to update_presentation).
    Known {
        id: CatalogueId::GoogleSlides,
        name: "Google Slides",
        publisher: "Google",
        url: "https://slidesmcp.googleapis.com/mcp/v1",
        before: None,
        also: &["slides"],
        reads: &[ConnectionReading::Presentations],
        changes: &[
            ConnectionChange::ReplaceInPresentations,
            ConnectionChange::AddSlides,
        ],
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: None,
    },
    // Microsoft Graph (ADR-0189): the tools are Jarvis's own.
    Known {
        id: CatalogueId::Outlook,
        name: "Outlook",
        publisher: "Microsoft",
        url: outlook::MAILBOX_URL,
        before: None,
        also: &["hotmail", "outlook.com"],
        reads: &[ConnectionReading::Mail, ConnectionReading::Drafts],
        changes: &[ConnectionChange::WriteDrafts, ConnectionChange::SendMail],
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: None,
    },
    Known {
        id: CatalogueId::OutlookCalendar,
        name: "Agenda Outlook",
        publisher: "Microsoft",
        url: outlook::CALENDAR_URL,
        before: None,
        also: &["outlook-calendar", "calendrier-outlook"],
        reads: &[ConnectionReading::Events],
        changes: &[
            ConnectionChange::CreateEvents,
            ConnectionChange::UpdateEvents,
        ],
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: None,
    },
];

/// The catalogue servers and official registry services Jarvis knows
/// (ADR-0187).
#[must_use]
pub fn known_services() -> KnownServices {
    KnownServices {
        servers: KNOWN.iter().filter_map(server).collect(),
        official: official::SERVICES.to_vec(),
    }
}

/// `known` as the protocol carries it; `None`, logged, for a name or an
/// address the protocol refuses (a test reads every entry).
fn server(known: &Known) -> Option<KnownServer> {
    let read = || -> Result<KnownServer, ConnectionInputError> {
        Ok(KnownServer {
            entry: CatalogueEntry {
                id: known.id,
                name: ConnectionText::new(known.name)?,
                publisher: ConnectionText::new(known.publisher)?,
                url: ConnectionUrl::parse(known.url)?,
                reads: known.reads.to_vec(),
                changes: known.changes.to_vec(),
                sign_in: known.sign_in,
            },
            before: known.before.map(ConnectionUrl::parse).transpose()?,
            also: known.also,
            suggestion: known.suggestion,
        })
    };
    read()
        .inspect_err(|err| {
            tracing::error!(
                server = known.name,
                error = %err,
                "a server of the catalogue is unreadable"
            );
        })
        .ok()
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{Lang, SUGGESTION_MAX_CHARS};

    use super::super::google::google_servers;
    use super::*;

    #[test]
    fn every_known_server_is_offered_agenda_first() {
        let known = known_services();
        let ids: Vec<CatalogueId> = known.entries().map(|entry| entry.id).collect();
        assert_eq!(
            ids,
            [
                CatalogueId::GoogleCalendar,
                CatalogueId::Gmail,
                CatalogueId::GoogleDrive,
                CatalogueId::GoogleSheets,
                CatalogueId::GoogleDocs,
                CatalogueId::GoogleSlides,
                CatalogueId::Outlook,
                CatalogueId::OutlookCalendar,
            ]
        );
    }

    #[test]
    fn a_google_server_is_reached_without_elicitation_with_jarviss_client() {
        for entry in known_services().entries() {
            assert_eq!(entry.sign_in, CatalogueSignIn::ClientOfJarvis);
            if matches!(
                entry.id,
                CatalogueId::Outlook | CatalogueId::OutlookCalendar
            ) {
                assert_eq!(entry.publisher.as_str(), "Microsoft");
                continue;
            }
            assert_eq!(entry.publisher.as_str(), "Google");
            assert!(entry.url.as_str().ends_with("/mcp/v1"), "{}", entry.url);
        }
    }

    #[test]
    fn a_suggestion_is_a_short_phrase_of_a_tool_the_server_offers() {
        let suggestions: Vec<_> = known_services()
            .servers
            .iter()
            .filter_map(|known| Some((known.entry.id, known.suggestion?)))
            .collect();
        for (id, suggestion) in &suggestions {
            let offered = match id {
                CatalogueId::GoogleCalendar => agenda::OFFERED,
                CatalogueId::Gmail => gmail::OFFERED,
                _ => panic!("{id:?}: name the tools it offers"),
            };
            assert!(offered.contains(&suggestion.tool), "{}", suggestion.tool);
            for phrase in [suggestion.en, suggestion.fr] {
                assert_ne!(phrase.trim(), "");
                assert!(phrase.chars().count() <= SUGGESTION_MAX_CHARS, "{phrase}");
            }
        }
        assert_eq!(suggestions.len(), 2);
    }

    #[test]
    fn a_suggestion_is_said_in_every_language() {
        let known = known_services();
        for server in &known.servers {
            let Some(suggestion) = server.suggestion else {
                continue;
            };
            let said = known.suggestion(&server.entry.url, suggestion.tool);
            let said = serde_json::to_value(said).unwrap();
            let languages = said.as_object().map(serde_json::Map::len);
            assert_eq!(languages, Some(Lang::ALL.len()), "{}", suggestion.tool);
        }
    }

    #[test]
    fn every_entry_says_what_it_reads_and_changes() {
        for entry in known_services().entries() {
            assert!(!entry.reads.is_empty(), "{}", entry.name);
            assert!(!entry.changes.is_empty(), "{}", entry.name);
        }
    }

    #[test]
    fn the_protocols_mock_matches_this_adapter() {
        let adapter = known_services();
        let mock = jarvis_protocol::mock::known_services();
        assert_eq!(adapter.servers, mock.servers);
        for line in &mock.official {
            assert!(adapter.official.contains(line), "{}", line.entry);
        }
    }

    #[test]
    fn every_google_server_of_the_catalogue_has_its_origin_in_google_servers() {
        let registered = google_servers();
        let known = known_services();
        // Outlook is Microsoft Graph, no server of Google's (ADR-0189).
        let google: Vec<&CatalogueEntry> = known
            .entries()
            .filter(|entry| {
                !matches!(
                    entry.id,
                    CatalogueId::Outlook | CatalogueId::OutlookCalendar
                )
            })
            .collect();
        assert_eq!(google.len(), registered.len());
        for entry in google {
            assert!(
                registered.iter().any(|server| server.serves(&entry.url)),
                "{} has no matching origin in google::SERVERS",
                entry.url
            );
        }
    }
}
