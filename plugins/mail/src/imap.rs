//! The IMAP adapter of the mailbox port: implicit TLS, a login with SASL
//! `PLAIN` when the server offers it (else `LOGIN`), and only the commands
//! that read (`EXAMINE`, `FETCH` with `BODY.PEEK`, `SEARCH`) or move
//! (`MOVE`, RFC 6851). It sends no `STORE`, `EXPUNGE` or `DELETE`.

use std::collections::HashSet;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use imap_proto::{AttributeValue, Capability, MailboxDatum, NameAttribute, Response};
use tokio::io::{AsyncRead, AsyncWrite};

use crate::account::Account;
use crate::error::MailError;
use crate::mailbox::{Folder, Mail, Mailbox, Role, Session};
use crate::message;

mod text;
mod tls;
mod wire;

use text::{decode_folder, encode_folder, quoted};
use wire::Wire;

/// The most of one mail read for a thread: `jarvis.files`' read limit.
pub(crate) const MAIL_BYTES: u32 = 256 * 1024;

/// The headers a listing reads.
const LISTED_HEADERS: &str =
    "BODY.PEEK[HEADER.FIELDS (FROM TO SUBJECT DATE MESSAGE-ID IN-REPLY-TO REFERENCES)]";

/// The mailbox of an IMAP account.
#[derive(Debug)]
pub(crate) struct ImapMailbox {
    account: Account,
}

impl ImapMailbox {
    pub(crate) fn new(account: Account) -> Self {
        Self { account }
    }
}

#[async_trait]
impl Mailbox for ImapMailbox {
    async fn open(&self) -> Result<Box<dyn Session>, MailError> {
        let stream = tls::connect(&self.account.host, self.account.port).await?;
        let session = ImapSession::login(stream, &self.account).await?;
        Ok(Box::new(session))
    }
}

/// A logged-in IMAP session on `stream`.
pub(crate) struct ImapSession<S> {
    wire: Wire<S>,
    can_move: bool,
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send> ImapSession<S> {
    /// Reads the greeting and logs in.
    ///
    /// # Errors
    ///
    /// [`MailError::Login`] when the server refuses the account,
    /// [`MailError::Unsupported`] when it offers no login over this
    /// connection.
    pub(crate) async fn login(stream: S, account: &Account) -> Result<Self, MailError> {
        let mut wire = Wire::greet(stream).await?;
        let offered = capabilities(&mut wire).await?;
        if offered.contains("AUTH=PLAIN") {
            let plain = STANDARD.encode(format!(
                "\0{}\0{}",
                account.username,
                account.password.expose()
            ));
            wire.authenticate("AUTHENTICATE PLAIN", &plain).await?;
        } else if offered.contains("LOGINDISABLED") {
            return Err(MailError::Unsupported(
                "the mail server offers no login this plugin can use",
            ));
        } else {
            let (Ok(user), Ok(password)) =
                (quoted(&account.username), quoted(account.password.expose()))
            else {
                return Err(MailError::Unsupported(
                    "the mail server's LOGIN cannot carry a user name or password with characters outside ASCII",
                ));
            };
            wire.run(&format!("LOGIN {user} {password}"), "log in")
                .await
                .map_err(|error| match error {
                    MailError::Refused { .. } => MailError::Login,
                    other => other,
                })?;
        }
        let offered = capabilities(&mut wire).await?;
        Ok(Self {
            wire,
            can_move: offered.contains("MOVE"),
        })
    }

    /// Opens `folder`, read-only unless `writable`; gives its mail count.
    async fn open(&mut self, folder: &str, writable: bool) -> Result<u32, MailError> {
        let (command, action) = if writable {
            ("SELECT", "open the folder")
        } else {
            ("EXAMINE", "open the folder")
        };
        let name = quoted(&encode_folder(folder))?;
        let data = self.wire.run(&format!("{command} {name}"), action).await?;
        Ok(data
            .iter()
            .find_map(|response| match response {
                Response::MailboxData(MailboxDatum::Exists(count)) => Some(*count),
                _ => None,
            })
            .unwrap_or(0))
    }

    async fn search(&mut self, criteria: &str) -> Result<Vec<u32>, MailError> {
        let data = self
            .wire
            .run(&format!("UID SEARCH {criteria}"), "search the folder")
            .await?;
        Ok(data
            .into_iter()
            .flat_map(|response| match response {
                Response::MailboxData(MailboxDatum::Search(uids)) => uids,
                _ => Vec::new(),
            })
            .collect())
    }

    /// Fetches `items` for `set`, by UID or by sequence number, into mails.
    async fn fetch(
        &mut self,
        folder: &str,
        command: &str,
        with_text: bool,
    ) -> Result<Vec<Mail>, MailError> {
        let data = self.wire.run(command, "read the mails").await?;
        Ok(data
            .iter()
            .filter_map(|response| match response {
                Response::Fetch(_, attributes) => mail_of(folder, attributes, with_text),
                _ => None,
            })
            .collect())
    }
}

#[async_trait]
impl<S: AsyncRead + AsyncWrite + Unpin + Send> Session for ImapSession<S> {
    async fn folders(&mut self) -> Result<Vec<Folder>, MailError> {
        let data = self.wire.run(r#"LIST "" "*""#, "list the folders").await?;
        Ok(data
            .iter()
            .filter_map(|response| match response {
                Response::MailboxData(MailboxDatum::List(listed)) => Some(Folder {
                    name: decode_folder(&listed.name),
                    role: listed.name_attributes.iter().find_map(role),
                    selectable: !listed.name_attributes.iter().any(|attribute| {
                        matches!(attribute, NameAttribute::NoSelect)
                            || matches!(attribute, NameAttribute::Extension(name) if name.eq_ignore_ascii_case("\\NonExistent"))
                    }),
                }),
                _ => None,
            })
            .collect())
    }

    async fn recent(
        &mut self,
        folder: &str,
        limit: usize,
        unread_only: bool,
    ) -> Result<Vec<Mail>, MailError> {
        let count = self.open(folder, false).await?;
        let mut mails = if unread_only {
            let mut uids = self.search("UNSEEN").await?;
            uids.sort_unstable();
            let newest = &uids[uids.len().saturating_sub(limit)..];
            if newest.is_empty() {
                return Ok(Vec::new());
            }
            let command = format!("UID FETCH {} (UID FLAGS {LISTED_HEADERS})", set(newest));
            self.fetch(folder, &command, false).await?
        } else {
            if count == 0 || limit == 0 {
                return Ok(Vec::new());
            }
            let wanted = u32::try_from(limit).unwrap_or(u32::MAX);
            let first = count.saturating_sub(wanted - 1).max(1);
            let command = format!("FETCH {first}:{count} (UID FLAGS {LISTED_HEADERS})");
            self.fetch(folder, &command, false).await?
        };
        mails.sort_unstable_by_key(|mail| std::cmp::Reverse(mail.uid));
        Ok(mails)
    }

    async fn mails(
        &mut self,
        folder: &str,
        uids: &[u32],
        with_text: bool,
    ) -> Result<Vec<Mail>, MailError> {
        if uids.is_empty() {
            return Ok(Vec::new());
        }
        self.open(folder, false).await?;
        let items = if with_text {
            format!("BODY.PEEK[]<0.{MAIL_BYTES}>")
        } else {
            LISTED_HEADERS.to_owned()
        };
        let command = format!("UID FETCH {} (UID FLAGS {items})", set(uids));
        let wanted: HashSet<u32> = uids.iter().copied().collect();
        let mut mails = self.fetch(folder, &command, with_text).await?;
        mails.retain(|mail| wanted.contains(&mail.uid));
        Ok(mails)
    }

    async fn thread(&mut self, folder: &str, root: &str) -> Result<Vec<u32>, MailError> {
        self.open(folder, false).await?;
        let id = quoted(root)?;
        self.search(&format!("OR HEADER Message-ID {id} HEADER References {id}"))
            .await
    }

    async fn find(&mut self, folder: &str, message_id: &str) -> Result<Option<u32>, MailError> {
        self.open(folder, false).await?;
        let id = quoted(message_id)?;
        Ok(self
            .search(&format!("HEADER Message-ID {id}"))
            .await?
            .into_iter()
            .min())
    }

    async fn move_mails(&mut self, folder: &str, uids: &[u32], to: &str) -> Result<(), MailError> {
        if !self.can_move {
            return Err(MailError::Unsupported(
                "the mail server cannot move mails (no IMAP MOVE): moving them there means a copy and a deletion, which this plugin never does",
            ));
        }
        if uids.is_empty() {
            return Ok(());
        }
        self.open(folder, true).await?;
        let to = quoted(&encode_folder(to))?;
        self.wire
            .run(&format!("UID MOVE {} {to}", set(uids)), "move the mails")
            .await
            .map(drop)
    }

    async fn close(mut self: Box<Self>) {
        if let Err(error) = self.wire.run("LOGOUT", "log out").await {
            // The session ends either way: `BYE` comes before the answer.
            drop(error);
        }
    }
}

/// The capabilities the server offers, upper case.
async fn capabilities<S: AsyncRead + AsyncWrite + Unpin + Send>(
    wire: &mut Wire<S>,
) -> Result<HashSet<String>, MailError> {
    let data = wire.run("CAPABILITY", "list its capabilities").await?;
    Ok(data
        .iter()
        .flat_map(|response| match response {
            Response::Capabilities(list) => list.iter().map(capability).collect(),
            _ => Vec::new(),
        })
        .collect())
}

fn capability(capability: &Capability<'_>) -> String {
    match capability {
        Capability::Imap4rev1 => "IMAP4REV1".to_owned(),
        Capability::Auth(mechanism) => format!("AUTH={}", mechanism.to_ascii_uppercase()),
        Capability::Atom(atom) => atom.to_ascii_uppercase(),
    }
}

fn role(attribute: &NameAttribute<'_>) -> Option<Role> {
    match attribute {
        NameAttribute::Sent => Some(Role::Sent),
        NameAttribute::Drafts => Some(Role::Drafts),
        NameAttribute::Trash => Some(Role::Trash),
        NameAttribute::Junk => Some(Role::Junk),
        NameAttribute::Archive => Some(Role::Archive),
        NameAttribute::All => Some(Role::All),
        NameAttribute::Flagged => Some(Role::Flagged),
        _ => None,
    }
}

/// A fetched mail; `None` without a UID.
fn mail_of(folder: &str, attributes: &[AttributeValue<'_>], with_text: bool) -> Option<Mail> {
    let mut uid = None;
    let mut seen = false;
    let mut raw: &[u8] = &[];
    for attribute in attributes {
        match attribute {
            AttributeValue::Uid(value) => uid = Some(*value),
            AttributeValue::Flags(flags) => {
                seen = flags.iter().any(|flag| flag.eq_ignore_ascii_case("\\Seen"));
            }
            AttributeValue::BodySection {
                data: Some(data), ..
            } => raw = data,
            _ => {}
        }
    }
    Some(message::read(folder, uid?, seen, raw, with_text))
}

/// A UID set: the UIDs comma separated.
fn set(uids: &[u32]) -> String {
    uids.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests;
