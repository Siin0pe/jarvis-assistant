//! The popup surfaces of the plugins (JAR-169, ADR-0067): what a plugin may
//! ask the HUD to show beside the orb, as typed data and nothing else.
//!
//! A plugin declares `[[front.popups]]` with an `id` and a `surface` from the
//! closed [`PopupSurfaceKind`] list, and can only show a surface it declares.
//! What it shows is a [`PopupSurface`]: one struct per surface, text and
//! numbers only, never HTML (ADR-0030). The sentence about privacy is not
//! the plugin's to write: it picks a [`PrivacyNote`], and the HUD owns the
//! words. The core publishes `popup.shown` and `popup.closed`; the HUD closes
//! with `popup.close`, and a surface's buttons run the plugin's tools through
//! `tool.run`, announced and validated like any call.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

mod check;
mod surfaces;

pub use check::PopupError;
pub use surfaces::{
    AnswerPart, ChangeStatus, DiffLine, FileChangePopup, LookMode, LookRect, MailField,
    MailTemplatePart, MailTemplatePopup, OfficeApp, OfficeChangesPopup, PopupAction,
    PopupActionRole, ScreenExchange, ScreenLookPopup, SlideRender, SourcesPopup, WebSource,
};

/// The surfaces a popup may take, a closed list of the protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PopupSurfaceKind {
    /// A web search: its question, its answer and its sources.
    Sources,
    /// What Jarvis looked at on the screen, and its answer.
    ScreenLook,
    /// A change made to a file, as its lines.
    FileChange,
    /// An e-mail template, with the fields left to complete.
    MailTemplate,
    /// Changes made in an Office document.
    OfficeChanges,
}

/// A popup a plugin declares in `[[front.popups]]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PopupDecl {
    /// Identifier, unique within the plugin.
    pub id: String,
    /// The surface it shows.
    pub surface: PopupSurfaceKind,
}

/// What the HUD says about what left the computer, from a closed list: the
/// HUD holds the sentences, so a plugin cannot write « nothing left » itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PrivacyNote {
    /// An image looked at on this computer, not saved.
    AnalyzedLocallyNotSaved,
    /// Only the query went out, to the search service; the answer was written
    /// here.
    OnlyQuerySent,
    /// Nothing left the computer.
    NothingSent,
    /// The change can be undone for a while, and the old version is kept.
    KeptUndoable,
}

/// A popup shown, whole: what the HUD draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum PopupSurface {
    /// A web search.
    Sources(SourcesPopup),
    /// A look at the screen.
    ScreenLook(ScreenLookPopup),
    /// A change to a file.
    FileChange(FileChangePopup),
    /// An e-mail template.
    MailTemplate(MailTemplatePopup),
    /// Changes to an Office document.
    OfficeChanges(OfficeChangesPopup),
}

impl PopupSurface {
    /// The surface this data is for, what a plugin's declaration is matched
    /// against.
    #[must_use]
    pub const fn kind(&self) -> PopupSurfaceKind {
        match self {
            Self::Sources(_) => PopupSurfaceKind::Sources,
            Self::ScreenLook(_) => PopupSurfaceKind::ScreenLook,
            Self::FileChange(_) => PopupSurfaceKind::FileChange,
            Self::MailTemplate(_) => PopupSurfaceKind::MailTemplate,
            Self::OfficeChanges(_) => PopupSurfaceKind::OfficeChanges,
        }
    }
}
