//! What the core checks in a popup before it publishes it: the data
//! came from a plugin, so it is bounded, and the few places where it becomes
//! an address or a number are checked here, not trusted to the HUD.

use std::fmt::{self, Write as _};

use thiserror::Error;

use super::surface::{PopupSurface, PopupSurfaceKind};
use super::surfaces::{
    AnswerPart, DiffLine, FileChangePopup, OfficeChangesPopup, PopupAction, ScreenLookPopup,
    SlideRender, SourcesPopup,
};

/// The longest text of one field, in characters.
const MAX_TEXT: usize = 4_096;
/// The most paragraphs, parts, sources or changes of a list.
const MAX_ITEMS: usize = 200;
/// The most lines of a diff.
const MAX_LINES: usize = 500;
/// The largest slide render, as its address's length: about 1.5 MiB of image.
const MAX_IMAGE: usize = 2 * 1024 * 1024;
/// The most buttons.
const MAX_ACTIONS: usize = 4;
/// The address prefixes a slide render may have.
const IMAGE_PREFIXES: &[&str] = &[
    "data:image/png;base64,",
    "data:image/jpeg;base64,",
    "data:image/webp;base64,",
];

/// Why a popup is refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PopupError {
    /// No plugin has this id.
    #[error("unknown plugin {0}")]
    UnknownPlugin(String),
    /// The plugin is not running.
    #[error("plugin {0} is not running")]
    NotRunning(String),
    /// The plugin declares no popup of this id.
    #[error("plugin {plugin} declares no popup {popup}")]
    NotDeclared {
        /// The plugin.
        plugin: String,
        /// The popup id it asked for.
        popup: String,
    },
    /// The data is for another surface than the declared one.
    #[error("popup {popup} is declared as {declared:?}, not {given:?}")]
    WrongSurface {
        /// The popup id.
        popup: String,
        /// The declared surface.
        declared: PopupSurfaceKind,
        /// The surface of the data.
        given: PopupSurfaceKind,
    },
    /// The data breaks a rule.
    #[error("invalid popup: {0}")]
    Invalid(String),
}

fn invalid(reason: impl Into<String>) -> PopupError {
    PopupError::Invalid(reason.into())
}

fn text(field: &str, value: &str) -> Result<(), PopupError> {
    bounded(field, value.chars().count())
}

fn bounded(field: &str, characters: usize) -> Result<(), PopupError> {
    if characters > MAX_TEXT {
        return Err(invalid(format!("{field} is over {MAX_TEXT} characters")));
    }
    Ok(())
}

/// Counts the characters written to it, to measure a JSON value without
/// building its text.
struct Characters(usize);

impl fmt::Write for Characters {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        self.0 += part.chars().count();
        Ok(())
    }
}

fn count(field: &str, length: usize, most: usize) -> Result<(), PopupError> {
    if length > most {
        return Err(invalid(format!("{field} has more than {most} entries")));
    }
    Ok(())
}

impl PopupSurface {
    /// Checks the data: lists and texts bounded, citations, numbers and
    /// addresses consistent.
    ///
    /// # Errors
    ///
    /// [`PopupError::Invalid`] with the first rule broken.
    pub fn check(&self) -> Result<(), PopupError> {
        match self {
            Self::Sources(popup) => check_sources(popup),
            Self::ScreenLook(popup) => check_screen(popup),
            Self::FileChange(popup) => check_file(popup),
            Self::OfficeChanges(popup) => check_office(popup),
        }
    }
}

fn check_sources(popup: &SourcesPopup) -> Result<(), PopupError> {
    text("question", &popup.question)?;
    text("query", &popup.query)?;
    count("answer", popup.answer.len(), MAX_ITEMS)?;
    count("sources", popup.sources.len(), MAX_ITEMS)?;
    for source in &popup.sources {
        text("source title", &source.title)?;
        text("source domain", &source.domain)?;
        text("source url", &source.url)?;
        let lower = source.url.to_ascii_lowercase();
        if !lower.starts_with("https://") && !lower.starts_with("http://") {
            return Err(invalid("a source's address must be http or https"));
        }
    }
    for paragraph in &popup.answer {
        count("a paragraph", paragraph.len(), MAX_ITEMS)?;
        for part in paragraph {
            match part {
                AnswerPart::Text { text: words } => text("answer", words)?,
                AnswerPart::Cite { cite } => {
                    let known = usize::try_from(*cite)
                        .is_ok_and(|n| (1..=popup.sources.len()).contains(&n));
                    if !known {
                        return Err(invalid(format!("citation {cite} names no source")));
                    }
                }
            }
        }
    }
    Ok(())
}

fn check_screen(popup: &ScreenLookPopup) -> Result<(), PopupError> {
    if popup.area.width == 0 || popup.area.height == 0 {
        return Err(invalid("the area has no size"));
    }
    if let Some(exchange) = &popup.exchange {
        text("question", &exchange.question)?;
        text("answer", &exchange.answer)?;
    }
    Ok(())
}

fn check_file(popup: &FileChangePopup) -> Result<(), PopupError> {
    text("file", &popup.file)?;
    text("folder", &popup.folder)?;
    count("lines", popup.lines.len(), MAX_LINES)?;
    for line in &popup.lines {
        let (numbers, words) = match line {
            DiffLine::Kept {
                old_number,
                new_number,
                text,
            } => ([*old_number, *new_number], text),
            DiffLine::Removed { old_number, text } => ([*old_number, 1], text),
            DiffLine::Added { new_number, text } => ([1, *new_number], text),
        };
        if numbers.contains(&0) {
            return Err(invalid("line numbers start at 1"));
        }
        text("a line", words)?;
    }
    check_actions(&popup.actions)
}

fn check_office(popup: &OfficeChangesPopup) -> Result<(), PopupError> {
    text("document", &popup.document)?;
    count("changes", popup.changes.len(), MAX_ITEMS)?;
    for change in &popup.changes {
        text("change", change)?;
    }
    if let Some(slide) = &popup.slide {
        check_slide(slide)?;
    }
    check_actions(&popup.actions)
}

fn check_slide(slide: &SlideRender) -> Result<(), PopupError> {
    if slide.slide == 0 {
        return Err(invalid("slides start at 1"));
    }
    text("alt", &slide.alt)?;
    text("verdict", &slide.verdict)?;
    if slide.image.len() > MAX_IMAGE {
        return Err(invalid("the slide's render is too large"));
    }
    if !IMAGE_PREFIXES.iter().any(|p| slide.image.starts_with(p)) {
        return Err(invalid(
            "the slide's render must be a png, jpeg or webp data address",
        ));
    }
    Ok(())
}

fn check_actions(actions: &[PopupAction]) -> Result<(), PopupError> {
    count("actions", actions.len(), MAX_ACTIONS)?;
    for action in actions {
        if action.tool.is_empty() || action.tool.len() > 64 {
            return Err(invalid("an action needs a tool name of 1 to 64 characters"));
        }
        let mut arguments = Characters(0);
        write!(arguments, "{}", action.arguments)
            .map_err(|error| invalid(format!("action arguments: {error}")))?;
        bounded("action arguments", arguments.0)?;
    }
    Ok(())
}
