//! The tools' names, shared by the MCP face and the manifest's order: each
//! written once, in the enum.

use jarvis_protocol_derive::WireName;
use serde::Deserialize;

/// The tools of this plugin, in the order the model sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name", all = "ALL")]
pub(crate) enum AgendaTool {
    #[serde(rename = "agenda.list")]
    List,
    #[serde(rename = "agenda.create")]
    Create,
    #[serde(rename = "agenda.free_slots")]
    FreeSlots,
    #[serde(rename = "agenda.import")]
    Import,
}
