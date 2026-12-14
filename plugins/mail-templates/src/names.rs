//! The tools' names, each written once, in the enum the list and the
//! dispatch read.

use jarvis_protocol_derive::WireName;
use serde::Deserialize;

/// The tools of this plugin, in the order the model sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name", all = "ALL")]
pub(crate) enum TemplatesTool {
    #[serde(rename = "mail_templates.list")]
    List,
    #[serde(rename = "mail_templates.add")]
    Add,
    #[serde(rename = "mail_templates.update")]
    Update,
    #[serde(rename = "mail_templates.remove")]
    Remove,
    #[serde(rename = "mail_templates.fill")]
    Fill,
}
