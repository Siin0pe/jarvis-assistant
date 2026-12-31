//! The Google Slides tool names the protocol mock keeps for the core's tests
//! (JAR-728): the plugin owns the real ones.

/// Reads a presentation's slides and title, which the card of a change names.
pub(crate) const READ_PRESENTATION: &str = "read_presentation";
/// Reads one slide.
pub(crate) const READ_SLIDE_PAGE: &str = "read_slide_page";
/// Replaces every matching occurrence in a presentation.
pub(crate) const REPLACE_IN_SLIDES: &str = "replace_in_slides";
/// Adds a slide with a title and a text.
pub(crate) const ADD_SLIDE: &str = "add_slide";
