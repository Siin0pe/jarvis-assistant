//! The tools' arguments as the model sends them, refused when they hold an
//! unknown field.

use serde::Deserialize;

use crate::outbox::Person;

/// The folder a call names when it names none.
pub(crate) const INBOX: &str = "INBOX";

/// The most mails a listing gives: Gmail's largest page.
pub(crate) const LIST_MAX: usize = 50;
/// The mails a listing gives when the call says nothing: the first page
/// of `jarvis.websearch`'s results.
pub(crate) const LIST_DEFAULT: usize = 10;

fn inbox() -> String {
    INBOX.to_owned()
}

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

/// The mail a mail sent answers.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ReplyArg {
    #[serde(default = "inbox")]
    pub(crate) folder: String,
    pub(crate) uid: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SendArgs {
    pub(crate) to: Vec<Person>,
    #[serde(default)]
    pub(crate) cc: Vec<Person>,
    pub(crate) subject: String,
    pub(crate) body: String,
    pub(crate) reply: Option<ReplyArg>,
}
