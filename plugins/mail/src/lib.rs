//! `jarvis.mail`: the mail plugin's MCP server. It reads an IMAP mailbox
//! (folders, latest mails, a thread with its sent replies), keeps the
//! user's sorting rules written as sentences, moves mails into folders by
//! those rules, and moves a sort's mails back.
//!
//! The account comes from the plugin's settings, which the core passes as
//! `JARVIS_SETTING_HOST`, `_PORT`, `_USERNAME` and `_PASSWORD`, the password
//! from the system credential store; without them the mailbox tools say
//! what to set. The connection is implicit TLS (port 993 by default), the
//! certificate checked against the system's trust store; mails are read
//! with `BODY.PEEK`, so nothing is marked read, and moved with IMAP `MOVE`
//! (RFC 6851). The plugin sends no command that deletes or flags a mail,
//! and a sort never moves a mail into a trash or spam folder.
//!
//! Its record is `mail.json` under `<data folder>/plugin-data/jarvis.mail/`:
//! the rules, and the latest sorts with the `Message-ID` of each mail moved.
//!
//! ```
//! assert_eq!(jarvis_mail::DEFAULT_PORT, 993);
//! ```

#![forbid(unsafe_code)]
mod account;
mod book;
mod error;
mod imap;
mod mailbox;
mod message;
mod names;
mod outbox;
mod server;
mod smtp;
mod template;

pub use account::{Account, DEFAULT_PORT, DEFAULT_SMTP_PORT, Password, Sender};
pub use error::MailError;
pub use server::MailServer;
