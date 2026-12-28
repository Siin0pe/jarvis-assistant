//! `jarvis.mail`: the mail plugin's MCP server. It reads an IMAP mailbox
//! (latest mails, a thread with its sent replies) and sends a mail over SMTP.
//!
//! The account comes from the plugin's settings, which the core passes as
//! `JARVIS_SETTING_<KEY>`, the password from the system credential store: an
//! address and a password are enough for the providers of a closed table,
//! the servers are typed for any other. IMAP is reached over implicit TLS
//! (port 993 by default), SMTP over implicit TLS or STARTTLS as the
//! `smtp_security` setting says, the certificate checked against the
//! system's trust store. Mails are read with
//! `EXAMINE` and `BODY.PEEK`: nothing changes in the mailbox. The plugin
//! keeps no file.
//!
//! ```
//! assert_eq!(jarvis_mail::DEFAULT_PORT, 993);
//! ```

#![forbid(unsafe_code)]
mod account;
mod error;
mod imap;
mod mailbox;
mod message;
mod names;
mod outbox;
mod providers;
mod server;
mod smtp;

pub use account::{Account, DEFAULT_PORT, DEFAULT_SMTP_PORT, Password, Security, Sender};
pub use error::MailError;
pub use server::MailServer;
