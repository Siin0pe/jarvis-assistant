//! The names of Google Slides' tools that both the catalogue of Google's
//! servers and the confirmation card read, and the arguments of the two
//! changes, which the card shows and the session sends (ADR-0148).

use serde::Deserialize;
use serde_json::Value;

use super::arguments::{not_blank, one_line, replacement, unpadded};

/// Reads a presentation's slides and title, which the card of a change names.
pub(crate) const READ_PRESENTATION: &str = "read_presentation";
/// Reads one slide.
pub(crate) const READ_SLIDE_PAGE: &str = "read_slide_page";
/// The server's compound write tool, never offered to the model directly.
pub(crate) const UPDATE_PRESENTATION: &str = "update_presentation";
/// Replaces every matching occurrence in a presentation.
pub(crate) const REPLACE_IN_SLIDES: &str = "replace_in_slides";
/// Adds a slide with a title and a text.
pub(crate) const ADD_SLIDE: &str = "add_slide";

/// The tools that change a presentation, each shown on its own card.
pub(crate) const CHANGES: &[&str] = &[REPLACE_IN_SLIDES, ADD_SLIDE];

/// The arguments of [`REPLACE_IN_SLIDES`].
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ReplaceArguments {
    /// The presentation to change.
    pub(crate) presentation_id: String,
    /// The exact text replaced, everywhere it is.
    pub(crate) find: String,
    /// Empty removes every occurrence of `find`.
    pub(crate) replace: String,
}

/// The arguments of [`ADD_SLIDE`].
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AddSlideArguments {
    /// The presentation to change.
    pub(crate) presentation_id: String,
    /// The new slide's title, one line.
    pub(crate) title: String,
    /// The new slide's body.
    pub(crate) text: String,
}

impl ReplaceArguments {
    /// Reads `arguments`. An empty `replace` is said as such on the card.
    ///
    /// # Errors
    ///
    /// Why they cannot run: a wrong shape, a blank `find` or `replace`, which
    /// would show as nothing on the card, or a `find` of several lines.
    pub(crate) fn parse(arguments: &Value) -> Result<Self, String> {
        let read = Self::deserialize(arguments).map_err(|err| err.to_string())?;
        not_blank("presentationId", &read.presentation_id)?;
        replacement(&read.find, &read.replace)?;
        Ok(read)
    }
}

impl AddSlideArguments {
    /// Reads `arguments`.
    ///
    /// # Errors
    ///
    /// Why they cannot run: a wrong shape, a blank value, or a title of
    /// several lines, with a tab or with repeated spaces, which could pass on
    /// the card for the slide's text.
    pub(crate) fn parse(arguments: &Value) -> Result<Self, String> {
        let read = Self::deserialize(arguments).map_err(|err| err.to_string())?;
        not_blank("presentationId", &read.presentation_id)?;
        not_blank("title", &read.title)?;
        not_blank("text", &read.text)?;
        one_line("title", &read.title)?;
        unpadded("title", &read.title)?;
        Ok(read)
    }
}
