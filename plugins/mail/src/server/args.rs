//! The tools' arguments as the model sends them, refused when they hold an
//! unknown field.

use serde::Deserialize;

/// The folder a call names when it names none.
pub(crate) const INBOX: &str = "INBOX";

/// The most mails a listing gives: Gmail's largest page.
pub(crate) const LIST_MAX: usize = 50;
/// The mails a listing gives when the call says nothing: the first page
/// of `jarvis.websearch`'s results.
pub(crate) const LIST_DEFAULT: usize = 10;
/// The most moves of one sort: a listing's largest page.
pub(crate) const MOVES_MAX: usize = LIST_MAX;

fn inbox() -> String {
    INBOX.to_owned()
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NoArgs {}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ListArgs {
    #[serde(default = "inbox")]
    pub(crate) folder: String,
    pub(crate) limit: Option<usize>,
    #[serde(default)]
    pub(crate) unread: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ThreadArgs {
    #[serde(default = "inbox")]
    pub(crate) folder: String,
    pub(crate) uid: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RuleAddArgs {
    pub(crate) text: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RuleRemoveArgs {
    pub(crate) id: String,
}

/// One mail to move.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MoveArg {
    #[serde(default = "inbox")]
    pub(crate) folder: String,
    pub(crate) uid: u32,
    pub(crate) to: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SortArgs {
    pub(crate) moves: Vec<MoveArg>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct UndoArgs {
    pub(crate) sort: Option<String>,
}
