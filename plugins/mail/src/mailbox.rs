//! The mailbox port: what the tools need from a mail server, so the tools
//! are tested on a simulated mailbox and the IMAP adapter (`imap`) on a
//! scripted server. The port has no way to change the mailbox.

use async_trait::async_trait;

use crate::error::MailError;

/// The most of one mail read for a thread: `jarvis.files`' write limit.
pub(crate) const MAIL_BYTES: usize = 256 * 1024;

/// A folder of the mailbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Folder {
    /// Its name as the user reads it (decoded from modified UTF-7).
    pub(crate) name: String,
    /// Whether it holds the sent mails (`\Sent`, RFC 6154).
    pub(crate) sent: bool,
    /// Whether it can hold mails (`\Noselect` folders cannot).
    pub(crate) selectable: bool,
}

/// An attachment of a mail, as the bytes fetched so far hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Attachment {
    /// Its file name, or `None` when the part names none.
    pub(crate) name: Option<String>,
    /// Its decoded size in bytes from the bytes read.
    pub(crate) bytes: usize,
    /// Whether this attachment was cut short (a mail cut at [`MAIL_BYTES`] or
    /// an encoding broken at the end), so its real size is at least `bytes`.
    pub(crate) cut: bool,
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
    /// The copies, the same way.
    pub(crate) cc: String,
    /// Where the author asks to be answered, when not at `from`.
    pub(crate) reply_to: String,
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
    /// The `References` ids, without angle brackets, oldest first.
    pub(crate) references: Vec<String>,
    /// The body as plain text, when it was read.
    pub(crate) text: Option<String>,
    /// The mail's attachments, when the body was read.
    pub(crate) attachments: Vec<Attachment>,
    /// Whether the raw mail reached [`MAIL_BYTES`] and was cut short, so the
    /// last attachment may be larger and further ones may follow.
    pub(crate) cut: bool,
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
    /// (`root`) or reference it; none for a `root` no search can carry.
    async fn thread(&mut self, folder: &str, root: &str) -> Result<Vec<u32>, MailError>;
    /// Logs out; a failure changes nothing for the caller.
    async fn close(self: Box<Self>);
}
