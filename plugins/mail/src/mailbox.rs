//! The mailbox port: what the tools need from a mail server, so the tools
//! are tested on a simulated mailbox and the IMAP adapter (`imap`) on a
//! scripted server. The port has no way to delete or expunge a mail.

use async_trait::async_trait;

use crate::error::MailError;

/// What a folder is for, from its special-use attribute (RFC 6154).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// Sent mails.
    Sent,
    /// Drafts.
    Drafts,
    /// Deleted mails, which a server may purge.
    Trash,
    /// Spam, which a server may purge.
    Junk,
    /// Archived mails.
    Archive,
    /// Every mail (a virtual folder).
    All,
    /// Flagged mails (a virtual folder).
    Flagged,
}

/// A folder of the mailbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Folder {
    /// Its name as the user reads it (decoded from modified UTF-7).
    pub(crate) name: String,
    /// Its special use, when the server says it.
    pub(crate) role: Option<Role>,
    /// Whether it can hold mails (`\Noselect` folders cannot).
    pub(crate) selectable: bool,
}

/// Folder names a server purges or that stand for deletion, for servers
/// that mark no special use. Compared case-insensitively with the name's
/// last segment.
const PURGED_NAMES: [&str; 11] = [
    "trash",
    "bin",
    "deleted items",
    "deleted messages",
    "corbeille",
    "éléments supprimés",
    "messages supprimés",
    "junk",
    "junk e-mail",
    "spam",
    "courrier indésirable",
];

impl Folder {
    /// Whether mails moved here may be purged by the server: a sort never
    /// moves a mail into it, so a sort never stands for a deletion.
    pub(crate) fn purges(&self) -> bool {
        if matches!(self.role, Some(Role::Trash | Role::Junk)) {
            return true;
        }
        let last = self
            .name
            .rsplit(['/', '.'])
            .next()
            .unwrap_or(&self.name)
            .to_lowercase();
        PURGED_NAMES.contains(&last.as_str())
    }
}

/// A mail, as a listing or a thread reads it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Mail {
    /// Its folder.
    pub(crate) folder: String,
    /// Its UID in that folder.
    pub(crate) uid: u32,
    /// Whether the user has read it.
    pub(crate) seen: bool,
    /// The author, `Name <address>`.
    pub(crate) from: String,
    /// The recipients, `Name <address>`, comma separated.
    pub(crate) to: String,
    /// The `Date` header as RFC 3339, empty when absent.
    pub(crate) date: String,
    /// The same date as seconds since 1970, to order a thread.
    pub(crate) timestamp: Option<i64>,
    /// The subject.
    pub(crate) subject: String,
    /// The `Message-ID`, without its angle brackets.
    pub(crate) message_id: Option<String>,
    /// The first mail of its thread: the first `References` id, else
    /// `In-Reply-To`, else its own `Message-ID`.
    pub(crate) root: Option<String>,
    /// Where a reply goes: its `Reply-To`, `Name <address>`, empty when
    /// absent.
    pub(crate) reply_to: String,
    /// The `References` ids, without angle brackets, oldest first.
    pub(crate) references: Vec<String>,
    /// The body as plain text, when it was read.
    pub(crate) text: Option<String>,
}

/// Opens a session on the mailbox, one per tool call.
#[async_trait]
pub(crate) trait Mailbox: Send + Sync {
    /// Connects and logs in.
    ///
    /// # Errors
    ///
    /// [`MailError`] when the server cannot be reached or refuses the login.
    async fn open(&self) -> Result<Box<dyn Session>, MailError>;
}

/// A logged-in session.
#[async_trait]
pub(crate) trait Session: Send {
    /// Every folder.
    async fn folders(&mut self) -> Result<Vec<Folder>, MailError>;
    /// The `limit` latest mails of `folder`, headers only, newest first;
    /// only the unread ones when `unread_only`. Read without marking any
    /// as read.
    async fn recent(
        &mut self,
        folder: &str,
        limit: usize,
        unread_only: bool,
    ) -> Result<Vec<Mail>, MailError>;
    /// The mails of `folder` with these UIDs, with their text when
    /// `with_text`; a UID with no mail is left out. Read without marking
    /// any as read.
    async fn mails(
        &mut self,
        folder: &str,
        uids: &[u32],
        with_text: bool,
    ) -> Result<Vec<Mail>, MailError>;
    /// The UIDs of the mails of `folder` that are the thread's first mail
    /// (`root`) or reference it.
    async fn thread(&mut self, folder: &str, root: &str) -> Result<Vec<u32>, MailError>;
    /// The UID of a mail of `folder` with this `Message-ID`, the lowest
    /// when several share it.
    async fn find(&mut self, folder: &str, message_id: &str) -> Result<Option<u32>, MailError>;
    /// Moves these mails of `folder` into `to`, atomically per mail (IMAP
    /// `MOVE`, RFC 6851): never a copy then a deletion.
    async fn move_mails(&mut self, folder: &str, uids: &[u32], to: &str) -> Result<(), MailError>;
    /// Logs out; a failure changes nothing for the caller.
    async fn close(self: Box<Self>);
}
