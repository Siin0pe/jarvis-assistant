//! The tools' names, each written once, in the enum the list and the
//! dispatch read.

use jarvis_protocol_derive::WireName;
use serde::Deserialize;

/// The tools of this plugin, in the order the model sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name", all = "ALL")]
pub(crate) enum NotesTool {
    #[serde(rename = "notes.add")]
    Add,
    #[serde(rename = "notes.list")]
    List,
    #[serde(rename = "notes.read")]
    Read,
    #[serde(rename = "notes.update")]
    Update,
    #[serde(rename = "notes.remove")]
    Remove,
}
