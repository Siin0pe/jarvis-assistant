//! The catalogue (ADR-0104): the MCP servers online Jarvis knows, offered
//! in this order: Google Agenda, Gmail, Google Drive, Google Sheets, Google
//! Docs, then Google Slides.
//!
//! Each address is Google's whole endpoint (`/mcp/v1`), whose sending tools
//! ask an approval: Jarvis's own card gives it (ADR-0122). A connection
//! recorded with the older address, which cannot send, moves to it
//! ([`moved`]). What an entry reads and changes is the tools the model gets.

use jarvis_protocol::{
    CatalogueEntry, CatalogueId, CatalogueSignIn, Connection, ConnectionChange, ConnectionReading,
    ConnectionText, ConnectionUrl,
};

/// A server of the catalogue, as written here.
struct Known {
    id: CatalogueId,
    name: &'static str,
    publisher: &'static str,
    url: &'static str,
    /// Its address before (ADR-0104), which a recorded connection may have.
    before: Option<&'static str>,
    reads: &'static [ConnectionReading],
    changes: &'static [ConnectionChange],
    sign_in: CatalogueSignIn,
}

/// The servers, in the order they are offered.
const KNOWN: [Known; 6] = [
    // https://developers.google.com/workspace/guides/mcp-server-tools:
    // get_event, list_calendars, list_events, search_events, suggest_time;
    // create_event, update_event, respond_to_event.
    Known {
        id: CatalogueId::GoogleCalendar,
        name: "Google Agenda",
        publisher: "Google",
        url: "https://calendarmcp.googleapis.com/mcp/v1",
        before: Some("https://calendarmcp.googleapis.com/mcp/v1self"),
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
        reads: &[ConnectionReading::Files],
        changes: &[
            ConnectionChange::CreateFiles,
            ConnectionChange::UpdateFiles,
            ConnectionChange::ShareFiles,
            ConnectionChange::TrashFiles,
        ],
        sign_in: CatalogueSignIn::ClientOfJarvis,
    },
    // The same page (ADR-0146): get_spreadsheet, get_values;
    // append_values, update_values, update_formulas, batch_clear_values.
    Known {
        id: CatalogueId::GoogleSheets,
        name: "Google Sheets",
        publisher: "Google",
        url: "https://sheetsmcp.googleapis.com/mcp/v1",
        before: None,
        reads: &[ConnectionReading::Spreadsheets],
        changes: &[
            ConnectionChange::AppendRows,
            ConnectionChange::WriteCells,
            ConnectionChange::WriteFormulas,
            ConnectionChange::ClearCells,
        ],
        sign_in: CatalogueSignIn::ClientOfJarvis,
    },
    // The same page (ADR-0148): read_doc; append_to_doc, replace_in_doc
    // (translated to update_doc right before sending).
    Known {
        id: CatalogueId::GoogleDocs,
        name: "Google Docs",
        publisher: "Google",
        url: "https://docsmcp.googleapis.com/mcp/v1",
        before: None,
        reads: &[ConnectionReading::Documents],
        changes: &[
            ConnectionChange::AppendToDocuments,
            ConnectionChange::ReplaceInDocuments,
        ],
        sign_in: CatalogueSignIn::ClientOfJarvis,
    },
    // The same page (ADR-0148): read_presentation, read_slide_page;
    // replace_in_slides, add_slide (translated to update_presentation).
    Known {
        id: CatalogueId::GoogleSlides,
        name: "Google Slides",
        publisher: "Google",
        url: "https://slidesmcp.googleapis.com/mcp/v1",
        before: None,
        reads: &[ConnectionReading::Presentations],
        changes: &[
            ConnectionChange::ReplaceInPresentations,
            ConnectionChange::AddSlides,
        ],
        sign_in: CatalogueSignIn::ClientOfJarvis,
    },
];

/// The catalogue, in the order it is offered (`connection.catalogue`).
pub(crate) fn entries() -> Vec<CatalogueEntry> {
    KNOWN.iter().filter_map(entry).collect()
}

/// The catalogue's server at `url`, if it is one.
pub(super) fn server(url: &ConnectionUrl) -> Option<CatalogueId> {
    KNOWN
        .iter()
        .find(|known| known.url == url.as_str())
        .map(|known| known.id)
}

/// `connection` at its server's address of today: the account, its id and
/// its sign-in stay the same. A local connection is left as it is.
pub(super) fn moved(connection: Connection) -> Connection {
    let Connection::Online {
        id,
        name,
        url,
        publisher,
    } = connection
    else {
        return connection;
    };
    let now = KNOWN
        .iter()
        .find(|known| known.before == Some(url.as_str()))
        .and_then(entry);
    Connection::Online {
        id,
        name,
        url: now.map_or(url, |known| known.url),
        publisher,
    }
}

/// `known` as the protocol carries it; `None`, logged, for a name or an
/// address the protocol refuses (a test reads every entry).
fn entry(known: &Known) -> Option<CatalogueEntry> {
    let read = || -> Result<CatalogueEntry, jarvis_protocol::ConnectionInputError> {
        Ok(CatalogueEntry {
            id: known.id,
            name: ConnectionText::new(known.name)?,
            publisher: ConnectionText::new(known.publisher)?,
            url: ConnectionUrl::parse(known.url)?,
            reads: known.reads.to_vec(),
            changes: known.changes.to_vec(),
            sign_in: known.sign_in,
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
    use jarvis_protocol::Lang;

    use super::*;

    #[test]
    fn a_recorded_connection_moves_to_the_address_that_sends() {
        let at = |url: &str| Connection::Online {
            id: jarvis_protocol::ConnectionId::new("mail-1"),
            name: ConnectionText::new("Gmail").expect("a name"),
            url: ConnectionUrl::parse(url).expect("an address"),
            publisher: None,
        };
        let now = at("https://gmailmcp.googleapis.com/mcp/v1");
        assert_eq!(moved(at("https://gmailmcp.googleapis.com/mcp/v1self")), now);
        assert_eq!(moved(now.clone()), now);
        let other = at("https://mcp.example.com/mcp/v1self");
        assert_eq!(moved(other.clone()), other);
    }

    #[test]
    fn a_server_is_the_catalogues_by_its_whole_address() {
        let at = |url: &str| server(&ConnectionUrl::parse(url).expect("an address"));
        for entry in entries() {
            assert_eq!(server(&entry.url), Some(entry.id));
        }
        assert_eq!(at("https://mcp.example.com/mcp/v1"), None);
        assert_eq!(
            at("https://gmailmcp.googleapis.com.example.com/mcp/v1"),
            None
        );
    }

    #[test]
    fn every_known_server_is_offered_agenda_first() {
        let ids: Vec<CatalogueId> = entries().iter().map(|entry| entry.id).collect();
        assert_eq!(
            ids,
            [
                CatalogueId::GoogleCalendar,
                CatalogueId::Gmail,
                CatalogueId::GoogleDrive,
                CatalogueId::GoogleSheets,
                CatalogueId::GoogleDocs,
                CatalogueId::GoogleSlides,
            ]
        );
    }

    #[test]
    fn a_google_server_is_reached_without_elicitation_with_jarviss_client() {
        for entry in entries() {
            assert_eq!(entry.publisher.as_str(), "Google");
            assert!(entry.url.as_str().ends_with("/mcp/v1"), "{}", entry.url);
            assert_eq!(entry.sign_in, CatalogueSignIn::ClientOfJarvis);
        }
    }

    #[test]
    fn a_receipt_names_an_account_as_its_entry_does() {
        for entry in entries() {
            assert_eq!(
                crate::account_tool::account_name(entry.id, Lang::Fr),
                entry.name.as_str()
            );
        }
    }

    #[test]
    fn every_entry_says_what_it_reads_and_changes() {
        for entry in entries() {
            assert!(!entry.reads.is_empty(), "{}", entry.name);
            assert!(!entry.changes.is_empty(), "{}", entry.name);
        }
    }
}
