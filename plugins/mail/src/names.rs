//! The tools' names, shared by the MCP face and the manifest's order: each
//! written once, in the enum.

use jarvis_protocol_derive::WireName;
use serde::Deserialize;

/// The tools of this plugin, in the order the model sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name", all = "ALL")]
pub(crate) enum MailTool {
    #[serde(rename = "mail.folders")]
    Folders,
    #[serde(rename = "mail.list")]
    List,
    #[serde(rename = "mail.thread")]
    Thread,
    #[serde(rename = "mail.rules")]
    Rules,
    #[serde(rename = "mail.rule_add")]
    RuleAdd,
    #[serde(rename = "mail.rule_remove")]
    RuleRemove,
    #[serde(rename = "mail.sort")]
    Sort,
    #[serde(rename = "mail.undo")]
    Undo,
    #[serde(rename = "mail.templates")]
    Templates,
    #[serde(rename = "mail.template_add")]
    TemplateAdd,
    #[serde(rename = "mail.template_remove")]
    TemplateRemove,
    #[serde(rename = "mail.draft")]
    Draft,
    #[serde(rename = "mail.send")]
    Send,
}
