//! The names of Google Slides' tools that both the catalogue of Google's
//! servers and the confirmation card read, and the arguments of the two
//! changes, which the card shows and the session sends (ADR-0148).

use serde::Deserialize;
use serde_json::Value;

/// Reads a presentation's slides and title, which the card of a change names.
pub const READ_PRESENTATION: &str = "read_presentation";
/// Reads one slide.
pub const READ_SLIDE_PAGE: &str = "read_slide_page";
/// The server's compound write tool, never offered to the model directly.
pub const UPDATE_PRESENTATION: &str = "update_presentation";
/// Replaces every matching occurrence in a presentation.
pub const REPLACE_IN_SLIDES: &str = "replace_in_slides";
/// Adds a slide with a title and a text.
pub const ADD_SLIDE: &str = "add_slide";

/// The tools that change a presentation, each shown on its own card.
pub const CHANGES: &[&str] = &[REPLACE_IN_SLIDES, ADD_SLIDE];

/// The arguments of [`REPLACE_IN_SLIDES`].
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplaceArguments {
    /// The presentation to change.
    pub presentation_id: String,
    /// The exact text replaced, everywhere it is.
    pub find: String,
    /// Empty removes every occurrence of `find`.
    pub replace: String,
}

/// The arguments of [`ADD_SLIDE`].
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddSlideArguments {
    /// The presentation to change.
    pub presentation_id: String,
    /// The new slide's title, one line.
    pub title: String,
    /// The new slide's body.
    pub text: String,
}

impl ReplaceArguments {
    /// Reads `arguments`. An empty `replace` is said as such on the card.
    ///
    /// # Errors
    ///
    /// Why they cannot run: a wrong shape, a blank `find` or `replace`, which
    /// would show as nothing on the card, or a `find` of several lines, which
    /// could pass on the card for the new text.
    pub fn parse(arguments: &Value) -> Result<Self, String> {
        let read = Self::deserialize(arguments).map_err(|err| err.to_string())?;
        not_blank("presentationId", &read.presentation_id)?;
        not_blank("find", &read.find)?;
        one_line("find", &read.find)?;
        if !read.replace.is_empty() {
            not_blank("replace", &read.replace)?;
        }
        Ok(read)
    }
}

impl AddSlideArguments {
    /// Reads `arguments`.
    ///
    /// # Errors
    ///
    /// Why they cannot run: a wrong shape, a blank value, or a title of
    /// several lines, which could pass on the card for the slide's text.
    pub fn parse(arguments: &Value) -> Result<Self, String> {
        let read = Self::deserialize(arguments).map_err(|err| err.to_string())?;
        not_blank("presentationId", &read.presentation_id)?;
        not_blank("title", &read.title)?;
        not_blank("text", &read.text)?;
        one_line("title", &read.title)?;
        Ok(read)
    }
}

fn not_blank(argument: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("`{argument}` cannot be empty or only spaces"));
    }
    Ok(())
}

fn one_line(argument: &str, value: &str) -> Result<(), String> {
    if value.contains(['\n', '\r']) {
        return Err(format!("`{argument}` is one line"));
    }
    Ok(())
}
