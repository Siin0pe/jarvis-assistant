//! Mock [`KnownServices`] for tests outside `jarvis-plugins`: the eight
//! catalogue entries and the official registry services the core's tests
//! exercise. A test in `jarvis-plugins` checks that they stay in step with the
//! adapter's.

use crate::connection::{
    CatalogueEntry, CatalogueId, CatalogueSignIn, ConnectionChange, ConnectionReading,
    ConnectionText, ConnectionUrl, KnownServer, KnownServices, KnownSuggestion, OfficialService,
    agenda, gmail, outlook,
};

struct ServerSpec {
    id: CatalogueId,
    name: &'static str,
    url: &'static str,
    before: Option<&'static str>,
    also: &'static [&'static str],
    reads: &'static [ConnectionReading],
    changes: &'static [ConnectionChange],
    suggestion: Option<KnownSuggestion>,
}

const SERVERS: [ServerSpec; 8] = [
    ServerSpec {
        id: CatalogueId::GoogleCalendar,
        name: "Google Agenda",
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
        suggestion: Some(KnownSuggestion {
            tool: agenda::LIST_EVENTS,
            en: "What's on my calendar?",
            fr: "Qu'est-ce que j'ai de prévu ?",
        }),
    },
    ServerSpec {
        id: CatalogueId::Gmail,
        name: "Gmail",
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
        suggestion: Some(KnownSuggestion {
            tool: gmail::SEARCH_THREADS,
            en: "Search my e-mails",
            fr: "Cherche dans mes e-mails",
        }),
    },
    ServerSpec {
        id: CatalogueId::GoogleDrive,
        name: "Google Drive",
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
        suggestion: None,
    },
    ServerSpec {
        id: CatalogueId::GoogleSheets,
        name: "Google Sheets",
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
        suggestion: None,
    },
    ServerSpec {
        id: CatalogueId::GoogleDocs,
        name: "Google Docs",
        url: "https://docsmcp.googleapis.com/mcp/v1",
        before: None,
        also: &["docs"],
        reads: &[ConnectionReading::Documents],
        changes: &[
            ConnectionChange::AppendToDocuments,
            ConnectionChange::ReplaceInDocuments,
        ],
        suggestion: None,
    },
    ServerSpec {
        id: CatalogueId::GoogleSlides,
        name: "Google Slides",
        url: "https://slidesmcp.googleapis.com/mcp/v1",
        before: None,
        also: &["slides"],
        reads: &[ConnectionReading::Presentations],
        changes: &[
            ConnectionChange::ReplaceInPresentations,
            ConnectionChange::AddSlides,
        ],
        suggestion: None,
    },
    ServerSpec {
        id: CatalogueId::Outlook,
        name: "Outlook",
        url: outlook::MAILBOX_URL,
        before: None,
        also: &["hotmail", "outlook.com"],
        reads: &[ConnectionReading::Mail, ConnectionReading::Drafts],
        changes: &[ConnectionChange::WriteDrafts, ConnectionChange::SendMail],
        suggestion: None,
    },
    ServerSpec {
        id: CatalogueId::OutlookCalendar,
        name: "Agenda Outlook",
        url: outlook::CALENDAR_URL,
        before: None,
        also: &["outlook-calendar", "calendrier-outlook"],
        reads: &[ConnectionReading::Events],
        changes: &[
            ConnectionChange::CreateEvents,
            ConnectionChange::UpdateEvents,
        ],
        suggestion: None,
    },
];

const OFFICIAL: [OfficialService; 4] = [
    OfficialService {
        names: &["notion"],
        entry: "com.notion/mcp",
        domain: "notion.com",
    },
    OfficialService {
        names: &["linear"],
        entry: "app.linear/linear",
        domain: "linear.app",
    },
    OfficialService {
        names: &["airtable"],
        entry: "com.airtable/mcp",
        domain: "airtable.com",
    },
    OfficialService {
        names: &["todoist"],
        entry: "net.todoist/mcp",
        domain: "todoist.net",
    },
];

fn server(spec: &ServerSpec) -> Option<KnownServer> {
    let publisher = match spec.id {
        CatalogueId::Outlook | CatalogueId::OutlookCalendar => "Microsoft",
        _ => "Google",
    };
    Some(KnownServer {
        entry: CatalogueEntry {
            id: spec.id,
            name: ConnectionText::new(spec.name).ok()?,
            publisher: ConnectionText::new(publisher).ok()?,
            url: ConnectionUrl::parse(spec.url).ok()?,
            reads: spec.reads.to_vec(),
            changes: spec.changes.to_vec(),
            sign_in: CatalogueSignIn::ClientOfJarvis,
        },
        before: spec.before.map(ConnectionUrl::parse).transpose().ok()?,
        also: spec.also,
        suggestion: spec.suggestion,
    })
}

/// Known services for tests that cannot depend on `jarvis-plugins`.
#[must_use]
pub fn known_services() -> KnownServices {
    KnownServices {
        servers: SERVERS.iter().filter_map(server).collect(),
        official: OFFICIAL.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mock_service_parses() {
        let known = known_services();
        assert_eq!(known.servers.len(), SERVERS.len());
        assert_eq!(known.official.len(), OFFICIAL.len());
    }
}
