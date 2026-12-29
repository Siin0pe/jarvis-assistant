//! What the loop remembers of the tool results already read in a turn: the
//! tools whose text came from outside, and the names plugins gave their
//! objects.

use super::super::tool_ids;

/// The turn's remembered tool results.
#[derive(Default)]
pub(super) struct Seen {
    /// The tools whose results, text from outside, the model read.
    pub(super) untrusted_sources: Vec<String>,
    /// The names plugins gave their objects, by plugin and id.
    pub(super) names: tool_ids::Names,
}
