//! Google's MCP servers, signed in to by the core (ADR-0121): each service's
//! account, its endpoint, the tools the model gets, its title lookup, its
//! cards and its place under the clock.

use crate::names::{agenda as agenda_tools, gmail, sheets};
use jarvis_protocol::ObjectKind;

use crate::cards;
use crate::docs;
use crate::object_lookup::{ObjectCards, ObjectLookup};
use crate::offered::{Kept, Offered, Reworded};
use crate::slides;

/// The arguments of a mail the card cannot show: a draft known by its id, a
/// page of HTML, a file as base64.
const UNSHOWN: &[&str] = &["draftId", "htmlBody", "attachments"];

/// Gmail's tools as the model gets them.
const GMAIL: Offered = Offered {
    kept: Kept::Only(gmail::OFFERED),
    reworded: &[
        Reworded {
            tool: gmail::SEARCH_THREADS,
            description: "Finds and lists the user's e-mails, the latest first. For « my last three \
                e-mails »: `query` \"in:inbox\", `pageSize` 3. `query` takes Gmail's search words \
                (from:, to:, subject:, is:unread, newer_than:7d). It gives each e-mail's sender, \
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
            tool: gmail::GET_THREAD,
            description: "Reads the whole text of a conversation, by its id. The id comes from \
                search_threads: load and call it first. Never ask the user for an id.",
            without: &["messageFormat"],
            described: &[],
        },
        Reworded {
            tool: gmail::GET_MESSAGE,
            description: "Reads the whole text of one e-mail, by its id. The id comes from \
                search_threads: load and call it first. Never ask the user for an id.",
            without: &["messageFormat"],
            described: &[],
        },
        Reworded {
            tool: gmail::SEND_MESSAGE,
            description: "Sends an e-mail now. Write the recipients in `to`, `cc` or `bcc`, the \
                `subject`, and the whole text in `body` (plain text, no Markdown): the user reads \
                them on a card and says yes before it leaves. To answer an e-mail, find it \
                with search_threads, then also give its id in `replyToMessageId` and its sender's \
                address in `to`. To send a draft, read \
                it with get_draft, then write its recipients, subject and text here.",
            without: &["draftId", "htmlBody", "attachments", "replyThreadId"],
            described: &[(
                "replyToMessageId",
                "Only to answer an e-mail the user received: its id, as search_threads gives it. \
                 Leave it out of a new e-mail.",
            )],
        },
        Reworded {
            tool: gmail::FORWARD,
            description: "Forwards an e-mail now, with its attachments, to the recipients in `to`, \
                `cc` or `bcc`. `forwardText` adds a text above it (plain text, no Markdown). The \
                user reads the recipients and the text on a card and says yes before it leaves.",
            without: UNSHOWN,
            described: &[],
        },
    ],
    translated: &[],
};

/// Agenda's tools as the model gets them.
const AGENDA: Offered = Offered {
    kept: Kept::Only(agenda_tools::OFFERED),
    reworded: &[],
    translated: &[],
};

const DRIVE: Offered = Offered {
    kept: Kept::Reworded,
    reworded: &[
        Reworded {
            tool: "search_files",
            description: "Finds Google Drive files by name, type or text inside them. Gives each \
                file's id, title and type. Call this first when the user names a file instead of \
                giving a link or id; never ask the user for an id.",
            without: &[
                "pageToken",
                "excludeContentSnippets",
                "snippetVerbosity",
                "includeRichMetadata",
                "includeExternalityState",
            ],
            described: &[
                (
                    "query",
                    "Google Drive search query, e.g. name contains 'contract', fullText contains \
                     'budget', mimeType = 'application/pdf'. Combine clauses with `and` or `or`.",
                ),
                (
                    "orderBy",
                    "Sort order: modifiedTime desc, modifiedTime asc, viewedByMeTime desc or \
                     viewedByMeTime asc.",
                ),
            ],
        },
        Reworded {
            tool: "list_recent_files",
            description: "Lists the user's most recently opened or modified Google Drive files, \
                newest first. Gives each file's id, title and dates.",
            without: &[],
            described: &[],
        },
        Reworded {
            tool: "get_file_metadata",
            description: "Reads a Google Drive file's title, type, owner and dates by its \
                `fileId`. The id comes from search_files, list_recent_files or a link the user \
                pasted: never ask the user for an id.",
            without: &[],
            described: &[],
        },
        Reworded {
            tool: "read_file_content",
            description: "Reads the text of a Google Drive file by its `fileId` (Google Docs, \
                Sheets, Slides, PDF or text files). The id comes from search_files, \
                list_recent_files or a link the user pasted: never ask the user for an id. If a \
                file is too large or unreadable, tell the user clearly.",
            without: &[],
            described: &[],
        },
        Reworded {
            tool: "create_file",
            description: "Creates a new file in Google Drive with `title`, optional UTF-8 text in \
                `textContent`, and `contentMimeType` (e.g. text/plain or text/markdown) when \
                sending text. The user reads the title and text on a card before it is created.",
            without: &[
                "mimeType",
                "base64Content",
                "parentId",
                "pregeneratedId",
                "disableConversionToGoogleType",
            ],
            described: &[
                ("textContent", "UTF-8 text content of the new file."),
                (
                    "contentMimeType",
                    "MIME type of `textContent`, e.g. text/plain or text/markdown.",
                ),
            ],
        },
        Reworded {
            tool: "copy_file",
            description: "Copies a Google Drive file by its `fileId`, with an optional new \
                `title`. The id comes from search_files, list_recent_files or a link the user \
                pasted. The user confirms on a card before the copy is made.",
            without: &["parentId", "pregeneratedId"],
            described: &[],
        },
        Reworded {
            tool: "update_file",
            description: "Renames a file (`title`), changes its `description` or stars it \
                (`starred`), by its `fileId`. Only files created by Jarvis can be changed with \
                these rights: if Google refuses on another file, tell the user clearly. The user \
                confirms on a card first.",
            without: &[
                "parentId",
                "readOnly",
                "readOnlyReason",
                "folderColorRgb",
                "upsertAppProperties",
                "removeAppProperties",
            ],
            described: &[],
        },
        Reworded {
            tool: "share_file",
            description: "Shares a Google Drive file (`fileId`) with one person or group by \
                `emailAddress` and `role` (`reader`, `commenter` or `writer`). Public link \
                sharing is not offered. Only files created by Jarvis can be shared with these \
                rights: if Google refuses on another file, tell the user clearly. Asked on a card \
                every time.",
            without: &["chatSpaceId", "permissionId", "expirationTime"],
            described: &[
                (
                    "emailAddress",
                    "E-mail address of the person or group to share the file with.",
                ),
                (
                    "role",
                    "Access right: reader (view), commenter (comment) or writer (edit).",
                ),
            ],
        },
        Reworded {
            tool: "trash_file",
            description: "Moves a Google Drive file to the trash by its `fileId`. Only files \
                created by Jarvis can be trashed with these rights: if Google refuses on another \
                file, tell the user clearly. Asked on a card every time.",
            without: &[],
            described: &[],
        },
    ],
    translated: &[],
};

const ROWS: (&str, &str) = (
    "values",
    "The rows, each a list of texts, numbers or booleans, none empty and no formula.",
);

const SHEETS: Offered = Offered {
    kept: Kept::Reworded,
    reworded: &[
        Reworded {
            tool: sheets::GET_SPREADSHEET,
            description: "Reads a Google Sheets spreadsheet's title, sheet names and sizes, not \
                its cells. `spreadsheetId` is in the link the user pasted \
                (docs.google.com/spreadsheets/d/ID/edit) or comes from search_files when Google \
                Drive is linked; otherwise ask the user for the link, or to link Google Drive to \
                find the spreadsheet by name.",
            without: &["includeGridData", "ranges", "fields", "commentsIncluded"],
            described: &[],
        },
        Reworded {
            tool: "get_values",
            description: "Reads the cells of one range of a Google Sheets spreadsheet, e.g. \
                `Sheet1!A1:D50`. Always ask for a range, never a whole large sheet: call \
                get_spreadsheet first for the sheet names and sizes, then read in parts and tell \
                the user which range you read. `spreadsheetId` is in the link the user pasted or \
                comes from search_files; otherwise ask the user for the link.",
            without: &[],
            described: &[],
        },
        Reworded {
            tool: sheets::APPEND_VALUES,
            description: "Adds rows after the last row of the table at `range` (e.g. \
                `Sheet1!A1`). `values` is a list of rows, each a list of cells: \
                [[\"2026-03-01\", \"Café\", 12]]. No empty cell and no formula here: \
                update_formulas writes formulas. The user reads every value on a card. \
                `spreadsheetId` is in the link the user pasted or comes from search_files; \
                otherwise ask the user for the link.",
            without: &[],
            described: &[ROWS],
        },
        Reworded {
            tool: sheets::UPDATE_VALUES,
            description: "Writes values in the cells of `range` (e.g. `Sheet1!B2:C3`). `values` \
                is a list of rows, each a list of cells. No empty value and no formula here: \
                batch_clear_values empties cells, update_formulas writes formulas. The user \
                reads every value on a card. `spreadsheetId` is in the link the user pasted or \
                comes from search_files; otherwise ask the user for the link.",
            without: &[],
            described: &[ROWS],
        },
        Reworded {
            tool: sheets::UPDATE_FORMULAS,
            description: "Writes formulas in the cells of `range`. `formulas` is a list of rows, \
                each a list of formulas starting with `=`: [[\"=SUM(B2:B10)\"]]. Asked on a card \
                every time. `spreadsheetId` is in the link the user pasted or comes from \
                search_files; otherwise ask the user for the link.",
            without: &[],
            described: &[],
        },
        Reworded {
            tool: sheets::BATCH_CLEAR_VALUES,
            description: "Empties the cells of the `ranges` (e.g. [\"Sheet1!A2:C2\"]). Asked on a \
                card every time. `spreadsheetId` is in the link the user pasted or comes from \
                search_files; otherwise ask the user for the link.",
            without: &[],
            described: &[],
        },
    ],
    translated: &[],
};

pub(crate) const SHEETS_OBJECT: ObjectLookup = ObjectLookup {
    tools: sheets::CHANGES,
    lookup_tool: sheets::GET_SPREADSHEET,
    kind: ObjectKind::Spreadsheet,
    id_arg: "spreadsheetId",
    fields: &["properties.title"],
    name_pointer: "/content/properties/title",
};

pub(crate) const DRIVE_OBJECT: ObjectLookup = ObjectLookup {
    tools: &["copy_file", "update_file", "share_file", "trash_file"],
    lookup_tool: "get_file_metadata",
    kind: ObjectKind::File,
    id_arg: "fileId",
    fields: &[],
    name_pointer: "/title",
};

/// What the plugin knows of one of Google's services.
#[derive(Clone, Copy)]
pub(crate) struct Service {
    /// The account id declared in the manifest.
    pub(crate) account: &'static str,
    /// Its origin, to which `/mcp/v1` leads.
    pub(crate) origin: &'static str,
    pub(crate) offered: Offered,
    pub(crate) object_lookup: Option<ObjectLookup>,
    pub(crate) cards: Option<ObjectCards>,
}

impl Service {
    pub(crate) fn is_offered(&self, tool: &str) -> bool {
        self.offered
            .translated
            .iter()
            .any(|action| action.name == tool)
            || match self.offered.kept {
                Kept::Only(names) => names.contains(&tool),
                Kept::Reworded => self.offered.reworded.iter().any(|one| one.tool == tool),
                Kept::AllBut(without) => !without.contains(&tool),
            }
    }
}

pub(crate) const SERVERS: [Service; 6] = [
    Service {
        account: "google_calendar",
        origin: "https://calendarmcp.googleapis.com",
        offered: AGENDA,
        object_lookup: None,
        cards: None,
    },
    Service {
        account: "gmail",
        origin: "https://gmailmcp.googleapis.com",
        offered: GMAIL,
        object_lookup: None,
        cards: None,
    },
    Service {
        account: "google_drive",
        origin: "https://drivemcp.googleapis.com",
        offered: DRIVE,
        object_lookup: Some(DRIVE_OBJECT),
        cards: Some(cards::DRIVE),
    },
    Service {
        account: "google_sheets",
        origin: "https://sheetsmcp.googleapis.com",
        offered: SHEETS,
        object_lookup: Some(SHEETS_OBJECT),
        cards: Some(cards::SHEETS),
    },
    Service {
        account: "google_docs",
        origin: "https://docsmcp.googleapis.com",
        offered: docs::OFFERED,
        object_lookup: Some(docs::OBJECT),
        cards: Some(cards::DOCS),
    },
    Service {
        account: "google_slides",
        origin: "https://slidesmcp.googleapis.com",
        offered: slides::OFFERED,
        object_lookup: Some(slides::OBJECT),
        cards: Some(cards::SLIDES),
    },
];

/// The service whose account and server own `tool`.
pub(crate) fn service_of_tool(tool: &str) -> Option<&'static Service> {
    SERVERS.iter().find(|server| server.is_offered(tool))
}

/// The lookup the card of `tool` needs for the object's name.
pub(crate) fn lookup_for(tool: &str) -> Option<&'static ObjectLookup> {
    let server = service_of_tool(tool)?;
    server
        .object_lookup
        .as_ref()
        .filter(|lookup| lookup.lookup_tool_for(tool).is_some())
}

#[cfg(test)]
mod tests;
