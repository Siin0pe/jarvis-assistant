//! Mock [`KnownServices`] for tests outside `jarvis-plugins`: the eight
//! catalogue entries and the official registry services the core's tests
//! exercise. A test in `jarvis-plugins` checks that they stay in step with the
//! adapter's.

use crate::connection::{
    CatalogueEntry, CatalogueId, CatalogueSignIn, ConnectionChange, ConnectionReading,
    ConnectionText, ConnectionUrl, KnownIds, KnownServer, KnownServices, KnownSuggestion,
    KnownTool, Localized, OfficialService, ServiceIcon, ServiceLink, ToolLabel, agenda, gmail,
    outlook,
};

mod tools;

struct ServerSpec {
    id: CatalogueId,
    name: &'static str,
    name_fr: &'static str,
    connection_name: &'static str,
    publisher: &'static str,
    url: &'static str,
    before: Option<&'static str>,
    also: &'static [&'static str],
    reads: &'static [ConnectionReading],
    changes: &'static [ConnectionChange],
    sign_in: CatalogueSignIn,
    suggestion: Option<KnownSuggestion>,
    summary: (&'static str, &'static str),
    example: Option<(&'static str, &'static str)>,
    icon: &'static str,
    link_title: (&'static str, &'static str),
    link_gives: (&'static str, &'static str),
    link_action: (&'static str, &'static str),
    tools: &'static [tools::Tool],
    ids: bool,
    mailbox: bool,
    linked_note: Option<&'static str>,
}

/// The servers, in the order they are offered.
const SERVERS: [ServerSpec; 8] = [
    // https://developers.google.com/workspace/guides/mcp-server-tools:
    // get_event, list_calendars, list_events, search_events, suggest_time;
    // create_event, update_event, respond_to_event.
    ServerSpec {
        id: CatalogueId::new("google_calendar"),
        name: "Google Calendar",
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
        name_fr: "Google Agenda",
        connection_name: "Google Agenda",
        summary: (
            "Your events and availability",
            "Tes événements et tes disponibilités",
        ),
        example: Some(("What do I have tomorrow?", "Qu'est-ce que j'ai demain ?")),
        icon: "M4 6h16v14H4zM4 10h16M8 3v5M16 3v5M8 14h3M13 14h3M8 17h3",
        link_title: ("Link your Google Calendar", "Lier ton agenda Google"),
        link_gives: (
            "I will be able to read your events, create and change them, and answer invitations. If Google asks, its page opens in your browser, then I go on with your request.",
            "Je pourrai lire tes événements, en créer, les modifier et répondre aux invitations. Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta demande.",
        ),
        link_action: ("Link my calendar", "Lier mon agenda"),
        tools: tools::AGENDA,
        ids: true,
        mailbox: false,
        linked_note: None,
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
    ServerSpec {
        id: CatalogueId::new("gmail"),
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
        name_fr: "Gmail",
        connection_name: "Gmail",
        summary: (
            "Your e-mails and drafts. Requires a Gmail mailbox.",
            "Tes mails et tes brouillons. Il faut une boîte Gmail.",
        ),
        example: Some((
            "Did I get any important e-mails today?",
            "J'ai reçu des e-mails importants aujourd'hui ?",
        )),
        icon: "M3 6h18v13H3zM3 7l9 7 9-7",
        link_title: ("Link your Gmail mailbox", "Lier ta boîte Gmail"),
        link_gives: (
            "I will be able to read and sort your e-mails, write drafts, and send an e-mail with your approval each time. If Google asks, its page opens in your browser, then I go on with your request.",
            "Je pourrai lire et ranger tes mails, écrire des brouillons, et envoyer un mail avec ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta demande.",
        ),
        link_action: ("Link my mailbox", "Lier ma boîte"),
        tools: tools::GMAIL,
        ids: true,
        mailbox: true,
        linked_note: Some(
            " A mail you write as a draft is not sent: say it is in the user's drafts.",
        ),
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
    ServerSpec {
        id: CatalogueId::new("google_drive"),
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
        name_fr: "Google Drive",
        connection_name: "Google Drive",
        summary: (
            "Your files and their contents",
            "Tes fichiers et leurs contenus",
        ),
        example: Some((
            "What are my latest files in Drive?",
            "Quels sont mes derniers fichiers dans Drive ?",
        )),
        icon: "M3 6h6l2 2.5h10v10.5H3z",
        link_title: ("Link your Google Drive", "Lier ton Google Drive"),
        link_gives: (
            "I will be able to search and read your files, create some, and change those I created. Sharing a file or moving it to the bin will ask for your approval each time. If Google asks, its page opens in your browser, then I go on with your request.",
            "Je pourrai chercher et lire tes fichiers, en créer, et modifier ceux que j'ai créés. Partager un fichier ou le mettre à la corbeille demandera ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta demande.",
        ),
        link_action: ("Link my Drive", "Lier mon Drive"),
        tools: tools::DRIVE,
        ids: false,
        mailbox: false,
        linked_note: None,
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: None,
    },
    // The same page (ADR-0146): get_spreadsheet, get_values;
    // append_values, update_values, update_formulas, batch_clear_values.
    ServerSpec {
        id: CatalogueId::new("google_sheets"),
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
        name_fr: "Google Sheets",
        connection_name: "Google Sheets",
        summary: (
            "Your spreadsheets and their cells",
            "Tes tableaux et leurs cellules",
        ),
        example: Some((
            "How do I point you to one of my Google Sheets spreadsheets?",
            "Comment te désigner un de mes tableaux Google Sheets ?",
        )),
        icon: "M4 4h16v16H4zM4 9h16M4 14h16M10 9v11",
        link_title: ("Link your Google Sheets", "Lier ton Google Sheets"),
        link_gives: (
            "I will be able to read your spreadsheets and write in them. Writing a formula or clearing cells will ask for your approval each time. If Google asks, its page opens in your browser, then I go on with your request.",
            "Je pourrai lire tes tableaux et y écrire. Écrire une formule ou vider des cases demandera ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta demande.",
        ),
        link_action: ("Link my spreadsheets", "Lier mes tableaux"),
        tools: tools::SHEETS,
        ids: false,
        mailbox: false,
        linked_note: None,
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: None,
    },
    // The same page (ADR-0148): read_doc; append_to_doc, replace_in_doc
    // (translated to update_doc right before sending).
    ServerSpec {
        id: CatalogueId::new("google_docs"),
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
        name_fr: "Google Docs",
        connection_name: "Google Docs",
        summary: (
            "Your documents and their text",
            "Tes documents et leur texte",
        ),
        example: Some((
            "How do I point you to one of my Google Docs documents?",
            "Comment te désigner un de mes documents Google Docs ?",
        )),
        icon: "M5 3h9l5 5v13H5zM14 3v5h5M9 12h6M9 16h4",
        link_title: ("Link your Google Docs", "Lier ton Google Docs"),
        link_gives: (
            "I will be able to read your documents and add text to them. Replacing text will ask for your approval each time. If Google asks, its page opens in your browser, then I go on with your request.",
            "Je pourrai lire tes documents et y ajouter du texte. Remplacer du texte demandera ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta demande.",
        ),
        link_action: ("Link my documents", "Lier mes documents"),
        tools: tools::DOCS,
        ids: false,
        mailbox: false,
        linked_note: None,
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: None,
    },
    // The same page (ADR-0148): read_presentation, read_slide_page;
    // replace_in_slides, add_slide (translated to update_presentation).
    ServerSpec {
        id: CatalogueId::new("google_slides"),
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
        name_fr: "Google Slides",
        connection_name: "Google Slides",
        summary: (
            "Your presentations and their slides",
            "Tes présentations et leurs diapos",
        ),
        example: Some((
            "How do I point you to one of my Google Slides presentations?",
            "Comment te désigner une de mes présentations Google Slides ?",
        )),
        icon: "M3 5h18v11H3zM12 16v4M8 20h8",
        link_title: ("Link your Google Slides", "Lier ton Google Slides"),
        link_gives: (
            "I will be able to read your presentations and add slides to them. Replacing text will ask for your approval each time. If Google asks, its page opens in your browser, then I go on with your request.",
            "Je pourrai lire tes présentations et y ajouter des diapos. Remplacer du texte demandera ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta demande.",
        ),
        link_action: ("Link my presentations", "Lier mes présentations"),
        tools: tools::SLIDES,
        ids: false,
        mailbox: false,
        linked_note: None,
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: None,
    },
    // Microsoft Graph (ADR-0189): the tools are Jarvis's own.
    ServerSpec {
        id: CatalogueId::new("outlook"),
        name: "Outlook",
        publisher: "Microsoft",
        url: outlook::MAILBOX_URL,
        before: None,
        also: &["hotmail", "outlook.com"],
        reads: &[ConnectionReading::Mail, ConnectionReading::Drafts],
        changes: &[ConnectionChange::WriteDrafts, ConnectionChange::SendMail],
        name_fr: "Outlook",
        connection_name: "Outlook",
        summary: (
            "Your e-mails and drafts. Requires an Outlook.com or Hotmail account.",
            "Tes e-mails et tes brouillons. Il faut un compte Outlook.com ou Hotmail.",
        ),
        example: Some((
            "Did I get any important e-mails today?",
            "J'ai reçu des e-mails importants aujourd'hui ?",
        )),
        icon: "M3 7h18v12H3zM3 7l9 7 9-7M7 4h10v3",
        link_title: ("Link your Outlook mailbox", "Lier ta boîte Outlook"),
        link_gives: (
            "I will be able to read your e-mails, write drafts, and send an e-mail with your approval each time. Microsoft's page opens in your browser, then I go on with your request.",
            "Je pourrai lire tes mails, écrire des brouillons, et envoyer un mail avec ton accord à chaque fois. La page de Microsoft s'ouvre dans ton navigateur, puis je reprends ta demande.",
        ),
        link_action: ("Link my mailbox", "Lier ma boîte"),
        tools: tools::OUTLOOK,
        ids: true,
        mailbox: true,
        linked_note: Some(
            " A mail you write as a draft is not sent: say it is in the user's drafts.",
        ),
        sign_in: CatalogueSignIn::ClientOfJarvis,
        suggestion: None,
    },
    ServerSpec {
        id: CatalogueId::new("outlook_calendar"),
        name: "Outlook Calendar",
        publisher: "Microsoft",
        url: outlook::CALENDAR_URL,
        before: None,
        also: &["outlook-calendar", "calendrier-outlook"],
        reads: &[ConnectionReading::Events],
        changes: &[
            ConnectionChange::CreateEvents,
            ConnectionChange::UpdateEvents,
        ],
        name_fr: "Agenda Outlook",
        connection_name: "Agenda Outlook",
        summary: (
            "Your events. Requires an Outlook.com or Hotmail account.",
            "Tes événements. Il faut un compte Outlook.com ou Hotmail.",
        ),
        example: Some(("What do I have tomorrow?", "Qu'est-ce que j'ai demain ?")),
        icon: "M4 6h16v14H4zM4 10h16M8 3v5M16 3v5M8 15h8",
        link_title: ("Link your Outlook calendar", "Lier ton agenda Outlook"),
        link_gives: (
            "I will be able to read your events, create and change them. Microsoft's page opens in your browser, then I go on with your request.",
            "Je pourrai lire tes événements, en créer et les modifier. La page de Microsoft s'ouvre dans ton navigateur, puis je reprends ta demande.",
        ),
        link_action: ("Link my calendar", "Lier mon agenda"),
        tools: tools::OUTLOOK_CALENDAR,
        ids: true,
        mailbox: false,
        linked_note: None,
        sign_in: CatalogueSignIn::ClientOfJarvis,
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
    let read = || -> Result<KnownServer, crate::connection::ConnectionInputError> {
        Ok(KnownServer {
            entry: CatalogueEntry {
                id: spec.id.clone(),
                name: Localized::en_fr(spec.name, spec.name_fr),
                connection_name: ConnectionText::new(spec.connection_name)?,
                publisher: ConnectionText::new(spec.publisher)?,
                url: ConnectionUrl::parse(spec.url)?,
                reads: spec.reads.to_vec(),
                changes: spec.changes.to_vec(),
                sign_in: spec.sign_in,
                summary: Localized::en_fr(spec.summary.0, spec.summary.1),
                example: spec.example.map(|(en, fr)| Localized::en_fr(en, fr)),
                icon: ServiceIcon::new(spec.icon)?,
                link: ServiceLink {
                    title: Localized::en_fr(spec.link_title.0, spec.link_title.1),
                    gives: Localized::en_fr(spec.link_gives.0, spec.link_gives.1),
                    action: Localized::en_fr(spec.link_action.0, spec.link_action.1),
                },
            },
            before: spec.before.map(ConnectionUrl::parse).transpose()?,
            also: spec.also,
            suggestion: spec.suggestion,
            tools: spec
                .tools
                .iter()
                .map(|tool| KnownTool {
                    name: tool.name.to_owned(),
                    label: tool.label.map(|(en, fr)| ToolLabel::en_fr(en, fr)),
                    receipt: tool.receipt.map(|(en, fr)| Localized::en_fr(en, fr)),
                    confirm: tool.confirm,
                })
                .collect(),
            ids: KnownIds {
                required: spec.ids,
                except: if spec.ids {
                    vec!["calendarId".to_owned(), "colorId".to_owned()]
                } else {
                    Vec::new()
                },
            },
            mailbox: spec.mailbox,
            linked_note: spec.linked_note.map(Localized::new),
        })
    };
    read()
        .inspect_err(|err| {
            tracing::error!(
                server = spec.name,
                error = %err,
                "a server of the catalogue is unreadable"
            );
        })
        .ok()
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
