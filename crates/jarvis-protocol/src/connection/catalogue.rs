//! The catalogue (ADR-0104): the services online Jarvis knows, each with
//! its address, its publisher, how its sign-in works, and what it can read
//! and change, for `connection.catalogue`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::address::{ConnectionText, ConnectionUrl};

/// A server of the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CatalogueId {
    /// Google Agenda, Google's MCP server for Google Calendar.
    GoogleCalendar,
    /// Gmail, Google's MCP server for Gmail.
    Gmail,
    /// Google Drive, Google's MCP server for Google Drive.
    GoogleDrive,
    /// Google Sheets, Google's MCP server for Google Sheets.
    GoogleSheets,
    /// Google Docs, Google's MCP server for Google Docs.
    GoogleDocs,
    /// Google Slides, Google's MCP server for Google Slides.
    GoogleSlides,
    /// Outlook.com and Hotmail mail, over Microsoft Graph (ADR-0189).
    Outlook,
    /// Outlook.com and Hotmail calendar, over Microsoft Graph (ADR-0189).
    OutlookCalendar,
}

/// What a server of the catalogue can read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ConnectionReading {
    /// The events of the user's calendars.
    Events,
    /// The calendars the user owns or follows.
    Calendars,
    /// When the user is free, to suggest a time.
    FreeTime,
    /// The mails and their threads, attachments named.
    Mail,
    /// The drafts.
    Drafts,
    /// The labels.
    Labels,
    /// The mail filters.
    Filters,
    /// The files of the user's Drive and their text.
    Files,
    /// The user's spreadsheets and their cells.
    Spreadsheets,
    /// The user's Google Docs documents and their text.
    Documents,
    /// The user's Google Slides presentations and their slides.
    Presentations,
}

/// What a server of the catalogue can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ConnectionChange {
    /// Create an event.
    CreateEvents,
    /// Change an event.
    UpdateEvents,
    /// Answer an invitation.
    AnswerInvitations,
    /// Write and change drafts.
    WriteDrafts,
    /// Send a mail, or forward one: asked each time (ADR-0122).
    SendMail,
    /// Create labels and put them on mails or take them off.
    LabelMail,
    /// Create mail filters.
    CreateFilters,
    /// Mark a mail as spam, or not.
    MarkSpam,
    /// Put a mail in the trash, or take it out: asked each time.
    TrashMail,
    /// Create or copy a file.
    CreateFiles,
    /// Rename or change a file Jarvis created.
    UpdateFiles,
    /// Share a file Jarvis created: asked each time.
    ShareFiles,
    /// Put a file Jarvis created in the trash: asked each time.
    TrashFiles,
    /// Add rows to a spreadsheet.
    AppendRows,
    /// Write values in cells.
    WriteCells,
    /// Write formulas in cells: asked each time.
    WriteFormulas,
    /// Empty cells: asked each time.
    ClearCells,
    /// Add text to the end of a document.
    AppendToDocuments,
    /// Replace every occurrence of a passage in a document.
    ReplaceInDocuments,
    /// Replace every occurrence of a passage in a presentation.
    ReplaceInPresentations,
    /// Add a slide with a title and a text.
    AddSlides,
}

/// How Jarvis signs in to a server of the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CatalogueSignIn {
    /// Jarvis registers itself with the server's authorization server: its
    /// Client ID Metadata Document, else Dynamic Client Registration.
    RegistersItself,
    /// The authorization server registers no client on its own: Jarvis
    /// signs in with the one its maintainers registered, and the user only
    /// signs in to their account (ADR-0121).
    ClientOfJarvis,
}

/// One server of the catalogue, as `connection.catalogue` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CatalogueEntry {
    /// Which server.
    pub id: CatalogueId,
    /// Its name, as the user knows it (« Google Agenda »).
    pub name: ConnectionText,
    /// Who publishes the server (« Google »).
    pub publisher: ConnectionText,
    /// The address of its MCP endpoint.
    pub url: ConnectionUrl,
    /// What it can read.
    pub reads: Vec<ConnectionReading>,
    /// What it can change: each change goes through the permission gate.
    pub changes: Vec<ConnectionChange>,
    /// How Jarvis signs in to it.
    pub sign_in: CatalogueSignIn,
}
