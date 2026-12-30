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
    ConnectionReading, ConnectionText, ConnectionUrl, KnownIds, KnownServer, KnownServices,
    KnownSuggestion, KnownTool, Localized, ServiceIcon, ServiceLink, ToolLabel,
};

mod official;
mod tools;

/// A server of the catalogue, as written here.
struct Known {
    id: CatalogueId,
    name: &'static str,
    name_fr: &'static str,
    connection_name: &'static str,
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
const KNOWN: [Known; 8] = [
    // https://developers.google.com/workspace/guides/mcp-server-tools:
    // get_event, list_calendars, list_events, search_events, suggest_time;
    // create_event, update_event, respond_to_event.
    Known {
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
    Known {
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
    Known {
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
    Known {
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
    Known {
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
    Known {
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
    Known {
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
    Known {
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
                id: known.id.clone(),
                name: Localized::en_fr(known.name, known.name_fr),
                connection_name: ConnectionText::new(known.connection_name)?,
                publisher: ConnectionText::new(known.publisher)?,
                url: ConnectionUrl::parse(known.url)?,
                reads: known.reads.to_vec(),
                changes: known.changes.to_vec(),
                sign_in: known.sign_in,
                summary: Localized::en_fr(known.summary.0, known.summary.1),
                example: known.example.map(|(en, fr)| Localized::en_fr(en, fr)),
                icon: ServiceIcon::new(known.icon)?,
                link: ServiceLink {
                    title: Localized::en_fr(known.link_title.0, known.link_title.1),
                    gives: Localized::en_fr(known.link_gives.0, known.link_gives.1),
                    action: Localized::en_fr(known.link_action.0, known.link_action.1),
                },
            },
            before: known.before.map(ConnectionUrl::parse).transpose()?,
            also: known.also,
            suggestion: known.suggestion,
            tools: known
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
                required: known.ids,
                except: if known.ids {
                    vec!["calendarId".to_owned(), "colorId".to_owned()]
                } else {
                    Vec::new()
                },
            },
            mailbox: known.mailbox,
            linked_note: known.linked_note.map(Localized::new),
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
        let ids: Vec<&str> = known.entries().map(|entry| entry.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "google_calendar",
                "gmail",
                "google_drive",
                "google_sheets",
                "google_docs",
                "google_slides",
                "outlook",
                "outlook_calendar",
            ]
        );
    }

    #[test]
    fn a_google_server_is_reached_without_elicitation_with_jarviss_client() {
        for entry in known_services().entries() {
            assert_eq!(entry.sign_in, CatalogueSignIn::ClientOfJarvis);
            if matches!(entry.id.as_str(), "outlook" | "outlook_calendar") {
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
            .filter_map(|known| Some((known.entry.id.clone(), known.suggestion?)))
            .collect();
        for (id, suggestion) in &suggestions {
            let offered = match id.as_str() {
                "google_calendar" => agenda::OFFERED,
                "gmail" => gmail::OFFERED,
                _ => panic!("{}: name the tools it offers", id.as_str()),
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
    fn every_offered_tool_of_google_and_outlook_is_described() {
        for (id, offered) in [
            ("google_calendar", agenda::OFFERED),
            ("gmail", gmail::OFFERED),
            ("outlook", outlook::OFFERED),
            ("outlook_calendar", outlook::CALENDAR_OFFERED),
        ] {
            let known = known_services();
            let server = known.service(&CatalogueId::new(id)).expect("a catalogue service");
            for tool in offered {
                assert!(server.tool(tool).is_some(), "{id}: {tool}");
            }
        }
    }

    #[test]
    fn every_entry_says_what_it_reads_and_changes() {
        for entry in known_services().entries() {
            assert!(!entry.reads.is_empty(), "{}", entry.name.get(Lang::En));
            assert!(!entry.changes.is_empty(), "{}", entry.name.get(Lang::En));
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
            .filter(|entry| !matches!(entry.id.as_str(), "outlook" | "outlook_calendar"))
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
