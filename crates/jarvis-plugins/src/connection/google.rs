//! Google's MCP servers, signed in to with Jarvis's own Google client
//! (ADR-0121): Google registers no client on its own.

use jarvis_protocol::connection::{agenda as agenda_tools, gmail, sheets};
use reqwest::Url;

use super::account::AccountLookup;
use super::registered::{RegisteredClient, RegisteredServer};
use crate::known_failure::KnownFailure;
use crate::object_lookup::ObjectLookup;
use crate::offered::{Kept, Offered, Reworded};
use crate::session::NextEventReader;

mod agenda;
mod docs;
mod slides;
mod translated;

pub use agenda::google_agenda_next_event;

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

/// Gmail's tools as the model gets them ([`gmail::OFFERED`]). `reply` names
/// a message and no recipient, so the card could not say who gets the mail:
/// `send_message` answers a mail too, its recipients written. The reading
/// tools say where an id comes from: asked for the last mails, the model
/// loaded `get_thread` alone and asked the user for an id (JAR-488).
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

/// Agenda's tools as the model gets them ([`agenda_tools::OFFERED`]).
const AGENDA: Offered = Offered {
    kept: Kept::Only(agenda_tools::OFFERED),
    reworded: &[],
    translated: &[],
};

/// Google Drive's tools as the model gets them (ADR-0145): nine tools out of
/// eighteen, and no tool Google adds later, narrowed to what the card can
/// show. `parentId` is kept out of creation, copy and update because the card
/// could not name the destination folder; `permissionId` and `chatSpaceId` are kept out of `share_file` so
/// sharing targets an e-mail address, never a public link.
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

/// The rows the two simple writes of Sheets take, in Jarvis's words: Google's
/// tell the model to send an empty text to empty a cell.
const ROWS: (&str, &str) = (
    "values",
    "The rows, each a list of texts, numbers or booleans, none empty and no formula.",
);

/// Google Sheets' tools as the model gets them (ADR-0146): the six simple
/// ones, and no tool Google adds later. `update_spreadsheet` takes operations
/// no card could show, and the two others change the shape of a spreadsheet.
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

/// Reads a spreadsheet's title from Google before showing the card for a tool
/// that names it only by `spreadsheetId` (ADR-0146). The field and where it is
/// read follow the REST API and the tool's output schema; no account tried it.
const SHEETS_OBJECT: ObjectLookup = ObjectLookup {
    tools: sheets::CHANGES,
    lookup_tool: sheets::GET_SPREADSHEET,
    id_arg: "spreadsheetId",
    fields: &["properties.title"],
    name_pointer: "/content/properties/title",
};

/// Reads a Drive file's title from Google before showing the card for a tool
/// that names it only by `fileId` (ADR-0145).
const DRIVE_OBJECT: ObjectLookup = ObjectLookup {
    tools: &["copy_file", "update_file", "share_file", "trash_file"],
    lookup_tool: "get_file_metadata",
    id_arg: "fileId",
    fields: &[],
    name_pointer: "/title",
};

/// What Jarvis knows of one of Google's servers.
struct GoogleServer {
    origin: &'static str,
    scopes: &'static [&'static str],
    known_failures: &'static [KnownFailure],
    offered: Offered,
    object_lookup: Option<ObjectLookup>,
    next_event: Option<NextEventReader>,
    account: Option<&'static str>,
}

/// The rights of each server, as Google lists them for its tools
/// (<https://developers.google.com/workspace/guides/configure-mcp-servers>).
/// Each server asks its own: Agenda never asks for the mails, Drive asks
/// only `drive.readonly` and `drive.file`, never full `drive` (ADR-0145),
/// Sheets asks `spreadsheets` alone (ADR-0146), Docs `documents` and Slides
/// `presentations` alone (ADR-0148), without the Drive rights Google also
/// lists for them.
const SERVERS: [GoogleServer; 6] = [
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
        object_lookup: None,
        next_event: Some(agenda::READER),
        account: None,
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
        object_lookup: None,
        next_event: None,
        account: Some(GMAIL_PROFILE),
    },
    GoogleServer {
        origin: "https://drivemcp.googleapis.com",
        scopes: &[
            "https://www.googleapis.com/auth/drive.readonly",
            "https://www.googleapis.com/auth/drive.file",
        ],
        known_failures: &[],
        offered: DRIVE,
        object_lookup: Some(DRIVE_OBJECT),
        next_event: None,
        account: None,
    },
    GoogleServer {
        origin: "https://sheetsmcp.googleapis.com",
        scopes: &["https://www.googleapis.com/auth/spreadsheets"],
        known_failures: &[],
        offered: SHEETS,
        object_lookup: Some(SHEETS_OBJECT),
        next_event: None,
        account: None,
    },
    GoogleServer {
        origin: "https://docsmcp.googleapis.com",
        scopes: &["https://www.googleapis.com/auth/documents"],
        known_failures: &[],
        offered: docs::OFFERED,
        object_lookup: Some(docs::OBJECT),
        next_event: None,
        account: None,
    },
    GoogleServer {
        origin: "https://slidesmcp.googleapis.com",
        scopes: &["https://www.googleapis.com/auth/presentations"],
        known_failures: &[],
        offered: slides::OFFERED,
        object_lookup: Some(slides::OBJECT),
        next_event: None,
        account: None,
    },
];

/// Gmail's `users.getProfile`, which `gmail.readonly` already allows
/// (<https://developers.google.com/workspace/gmail/api/reference/rest/v1/users/getProfile>).
const GMAIL_PROFILE: &str = "https://gmail.googleapis.com/gmail/v1/users/me/profile";

/// Where that answer holds the account's address.
const GMAIL_ADDRESS: &str = "/emailAddress";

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
                // A copy: each server owns its client.
                client: client.cloned(),
                scopes: known.scopes.iter().map(|&scope| scope.to_owned()).collect(),
                parameters: PARAMETERS.to_vec(),
                known_failures: known.known_failures,
                offered: known.offered,
                object_lookup: known.object_lookup,
                next_event: known.next_event,
                account: known.account.and_then(|url| {
                    Some(AccountLookup {
                        url: Url::parse(url).ok()?,
                        pointer: GMAIL_ADDRESS,
                    })
                }),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
