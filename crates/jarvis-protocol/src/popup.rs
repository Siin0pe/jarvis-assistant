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

mod check;
mod surface;
mod surfaces;

pub use check::PopupError;
pub use surface::{PopupDecl, PopupSurface, PopupSurfaceKind, PrivacyNote};
pub use surfaces::{
    AnswerPart, ChangeStatus, DiffLine, FileChangePopup, LookMode, LookRect, MailField,
    MailTemplatePart, MailTemplatePopup, OfficeApp, OfficeChangesPopup, PopupAction,
    PopupActionRole, ScreenExchange, ScreenLookPopup, SlideRender, SourcesPopup, WebSource,
};
