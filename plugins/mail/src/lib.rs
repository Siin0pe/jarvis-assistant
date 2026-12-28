//! `jarvis.mail`: the mail plugin's MCP server. It reads an IMAP mailbox
//! (latest mails, a thread with its sent replies) and sends a mail over SMTP.
//!
//! The account comes from the plugin's settings, which the core passes as
//! `JARVIS_SETTING_<KEY>`, the password from the system credential store:
//! the servers are typed in the settings, and without an IMAP server a tool
//! call asks Thunderbird's autoconfig by the address's domain alone, shows
//! the servers it can use, and the user enters them. Nothing found is used
//! or saved. IMAP is reached over implicit TLS (port 993 by default), SMTP
//! over implicit TLS or STARTTLS as the `smtp_security` setting says, the
//! certificate checked against the system's trust store. Mails are read with
//! `EXAMINE` and `BODY.PEEK`: nothing changes in the mailbox. The plugin
//! keeps no file.
//!
//! ```
//! assert_eq!(jarvis_mail::DEFAULT_PORT, 993);
//! ```

#![forbid(unsafe_code)]
mod account;
mod discovery;
mod error;
mod imap;
mod mailbox;
mod message;
mod names;
mod outbox;
mod server;
mod smtp;

pub use account::{Account, DEFAULT_PORT, DEFAULT_SMTP_PORT, Password, Security, Sender};
pub use error::MailError;
pub use server::MailServer;
