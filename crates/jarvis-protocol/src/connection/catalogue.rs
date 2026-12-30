//! The catalogue (ADR-0104): the services online Jarvis knows, each with
//! its address, its publisher, how its sign-in works, and what it can read
//! and change, for `connection.catalogue`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::address::{ConnectionText, ConnectionUrl};
use crate::ids::CatalogueId;
use crate::tool::Localized;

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

/// The longest drawing of a service's icon, in characters.
pub const SERVICE_ICON_MAX_CHARS: usize = 1024;

/// A service's icon: an SVG path, drawn by the HUD in the stroke of its
/// icons. Bounded and checked as path data alone, never HTML.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(export, type = "string")]
pub struct ServiceIcon(String);

impl ServiceIcon {
    /// `path` when it is SVG path data that fits.
    ///
    /// # Errors
    ///
    /// A [`ConnectionInputError`](super::ConnectionInputError) saying what
    /// does not fit.
    pub fn new(path: &str) -> Result<Self, super::ConnectionInputError> {
        let path = path.trim();
        if path.is_empty() {
            return Err(super::ConnectionInputError::Empty);
        }
        if path.chars().count() > SERVICE_ICON_MAX_CHARS {
            return Err(super::ConnectionInputError::TooLong);
        }
        if !path.chars().all(|ch| {
            matches!(
                ch,
                'M' | 'm'
                    | 'L'
                    | 'l'
                    | 'H'
                    | 'h'
                    | 'V'
                    | 'v'
                    | 'C'
                    | 'c'
                    | 'S'
                    | 's'
                    | 'Q'
                    | 'q'
                    | 'T'
                    | 't'
                    | 'A'
                    | 'a'
                    | 'Z'
                    | 'z'
                    | 'E'
                    | 'e'
                    | '0'..='9' | '.' | ',' | '-' | '+' | ' '
            )
        }) {
            return Err(super::ConnectionInputError::BadIcon);
        }
        Ok(Self(path.to_owned()))
    }

    /// The path data.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ServiceIcon {
    type Error = super::ConnectionInputError;

    fn try_from(path: String) -> Result<Self, Self::Error> {
        Self::new(&path)
    }
}

impl From<ServiceIcon> for String {
    fn from(icon: ServiceIcon) -> Self {
        icon.0
    }
}

/// The words of an account's link card, in each language: what the card
/// asks, what linking gives and the button's label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ServiceLink {
    /// The card's question, for example « Lier ta boîte Gmail ».
    pub title: Localized,
    /// What linking it gives, under the question.
    pub gives: Localized,
    /// The button that links it, for example « Lier ma boîte ».
    pub action: Localized,
}

/// One server of the catalogue, as `connection.catalogue` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CatalogueEntry {
    /// Which server.
    pub id: CatalogueId,
    /// Its name for the user, in each language (« Google Agenda »).
    pub name: Localized,
    /// Its name as the connection records it (« Google Agenda »).
    pub connection_name: ConnectionText,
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
    /// What the service opens, one line in the list of the add window.
    pub summary: Localized,
    /// The request « Essayer » offers once connected, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub example: Option<Localized>,
    /// Its icon, drawn by the HUD.
    pub icon: ServiceIcon,
    /// The words of the card that links one of its accounts.
    pub link: ServiceLink,
}
