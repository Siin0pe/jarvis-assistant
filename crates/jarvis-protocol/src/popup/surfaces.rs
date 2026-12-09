//! The data of each popup surface (JAR-169): the shapes the HUD's popups
//! already read (JAR-161 to JAR-163), in text and numbers.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A page the search found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct WebSource {
    /// The page's title, as the search service gave it.
    pub title: String,
    /// The site, shown under the title.
    pub domain: String,
    /// The page's address: `http` or `https`, checked by the core.
    pub url: String,
    /// `false` for a page found but not read, which the answer does not rest
    /// on.
    pub opened: bool,
}

/// A run of an answer's text, or the citation of a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum AnswerPart {
    /// Plain text.
    Text {
        /// The words.
        text: String,
    },
    /// A citation, by the source's number from 1.
    Cite {
        /// The number, within the sources.
        cite: u32,
    },
}

/// `Sources`: a web search and its answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SourcesPopup {
    /// What the user asked.
    pub question: String,
    /// What was sent to the search service.
    pub query: String,
    /// The answer's paragraphs, each a sequence of parts.
    pub answer: Vec<Vec<AnswerPart>>,
    /// The sources, numbered from 1 in this order.
    pub sources: Vec<WebSource>,
}

/// What the user asked Jarvis to look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LookMode {
    /// An area drawn.
    Zone,
    /// A window.
    Window,
    /// The whole screen.
    Screen,
}

/// A rectangle of the screen, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct LookRect {
    /// Left edge.
    pub x: u32,
    /// Top edge.
    pub y: u32,
    /// Width, above 0.
    pub width: u32,
    /// Height, above 0.
    pub height: u32,
}

/// The question put to Jarvis about the area, and its answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ScreenExchange {
    /// What the user asked.
    pub question: String,
    /// What Jarvis answered.
    pub answer: String,
}

/// `ScreenLook`: the area looked at, and the exchange once there is one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ScreenLookPopup {
    /// What was looked at.
    pub mode: LookMode,
    /// The area, in the screen's pixels.
    pub area: LookRect,
    /// The question and the answer, `None` while Jarvis looks.
    pub exchange: Option<ScreenExchange>,
}

/// One line of a diff. A kept line has a number in the file before the change
/// and one in the file after, a removed line only the first, an added line
/// only the second. The diff is computed by the plugin or the core, never by
/// the HUD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum DiffLine {
    /// A line around the change, unchanged.
    Kept {
        /// Its number before the change, from 1.
        old_number: u32,
        /// Its number after the change, from 1.
        new_number: u32,
        /// The line.
        text: String,
    },
    /// A line the change took out.
    Removed {
        /// Its number before the change, from 1.
        old_number: u32,
        /// The line.
        text: String,
    },
    /// A line the change put in.
    Added {
        /// Its number after the change, from 1.
        new_number: u32,
        /// The line.
        text: String,
    },
}

/// Where a file change stands, as the plugin reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ChangeStatus {
    /// Written.
    Applied,
    /// Being undone: the plugin restores the copy it kept.
    Undoing,
    /// Undone: the file has its earlier version back.
    Undone,
}

/// What a button of a surface does: the plugin's tool it runs through
/// `tool.run`, announced and validated like any call. The HUD words the button
/// from its `role`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PopupAction {
    /// What the button is, from a closed list.
    pub role: PopupActionRole,
    /// The tool, listed in the plugin's `[engine] tools`.
    pub tool: String,
    /// Its arguments.
    pub arguments: serde_json::Value,
}

/// The buttons a surface may carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PopupActionRole {
    /// « Annuler la modification ».
    Undo,
    /// « Ouvrir le fichier ».
    OpenFile,
    /// « Ouvrir dans la messagerie ».
    OpenInMail,
    /// « Voir dans Word », Excel or `PowerPoint`.
    OpenInOffice,
}

/// `FileChange`: a change Jarvis made to a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct FileChangePopup {
    /// The file's name.
    pub file: String,
    /// The folder that holds it, as the user knows it.
    pub folder: String,
    /// When the change was written, in milliseconds since the epoch.
    pub changed_at_ms: u64,
    /// Where the change stands.
    pub status: ChangeStatus,
    /// The lines of the diff.
    pub lines: Vec<DiffLine>,
    /// The buttons: undo and open.
    pub actions: Vec<PopupAction>,
}

/// A piece of a template's line: text, or the place of a field to complete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum MailTemplatePart {
    /// Plain text.
    Text {
        /// The words.
        text: String,
    },
    /// The place of a field, by its id.
    Field {
        /// The field's id, among the template's.
        field: String,
    },
}

/// One piece of information a template still needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct MailField {
    /// Identifier, unique within the template.
    pub id: String,
    /// The field's label.
    pub label: String,
    /// What stands in the text until it is filled.
    pub hole: String,
    /// The field's placeholder.
    pub example: String,
}

/// `MailTemplate`: a template, ready to be completed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct MailTemplatePopup {
    /// The template's name in the list.
    pub name: String,
    /// The recipient.
    pub to: String,
    /// The subject.
    pub subject: Vec<MailTemplatePart>,
    /// The body, one entry per paragraph.
    pub body: Vec<Vec<MailTemplatePart>>,
    /// The fields, in the order they are asked for.
    pub fields: Vec<MailField>,
    /// The button that opens the mail in the mail client.
    pub actions: Vec<PopupAction>,
}

/// The Office application a document opens in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum OfficeApp {
    /// Word.
    Word,
    /// Excel.
    Excel,
    /// `PowerPoint`.
    Powerpoint,
}

/// A slide Jarvis added, rendered and checked by the plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SlideRender {
    /// The slide's number, from 1.
    pub slide: u32,
    /// The render as a `data:image/png`, `jpeg` or `webp` base64 address,
    /// the only kind the HUD's policy allows: never a remote address.
    pub image: String,
    /// What the render shows, read by a screen reader.
    pub alt: String,
    /// What the check found.
    pub verdict: String,
}

/// `OfficeChanges`: changes made in a document, under its change tracking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct OfficeChangesPopup {
    /// The application.
    pub app: OfficeApp,
    /// The document's file name.
    pub document: String,
    /// One sentence per change, in the document's order.
    pub changes: Vec<String>,
    /// The slide added, with its render, for a presentation.
    pub slide: Option<SlideRender>,
    /// The button that opens the document in its application.
    pub actions: Vec<PopupAction>,
}
