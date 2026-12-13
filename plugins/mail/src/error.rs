//! Why a mail operation was not done, as the model reads it.
//!
//! No variant carries the password, a mail's text or a server line that
//! could quote one: a server's refusal keeps only its status and its
//! response code's name.

use std::io;
use std::path::PathBuf;

/// A refused or failed operation.
#[derive(Debug, thiserror::Error)]
pub enum MailError {
    /// The plugin's settings name no account.
    #[error(
        "no mail account is set: the user enters the IMAP server, the user name and the password in the Mail plugin's settings"
    )]
    NoAccount,
    /// The settings name no SMTP server, so nothing can be sent.
    #[error(
        "no SMTP server is set: the user enters it in the Mail plugin's settings to send mails"
    )]
    NoSender,
    /// A setting holds a value the plugin cannot use.
    #[error("the setting {key} is not usable: {reason}")]
    Setting {
        /// The setting's key.
        key: &'static str,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// An argument the model gave that names nothing usable.
    #[error("{0}")]
    Invalid(String),
    /// The server cannot be reached.
    #[error("the mail server {host}:{port} cannot be reached: {source}")]
    Connect {
        /// The server.
        host: String,
        /// Its port.
        port: u16,
        /// The system's reason.
        source: io::Error,
    },
    /// The TLS handshake failed or the certificate is not trusted.
    #[error("the mail server's TLS connection failed: {0}")]
    Tls(io::Error),
    /// The connection broke while the plugin spoke to the server.
    #[error("the connection to the mail server broke: {0}")]
    Link(io::Error),
    /// The call was cancelled.
    #[error("cancelled")]
    Cancelled,
    /// The server took longer than a call may last.
    #[error("the mail server did not answer within {seconds} s")]
    Slow {
        /// The limit.
        seconds: u64,
    },
    /// The server refused the user name or the password.
    #[error(
        "the mail server refused the user name or the password; the user checks them in the Mail plugin's settings"
    )]
    Login,
    /// The server answered `NO` or `BAD` to a command.
    #[error("the mail server refused to {action}")]
    Refused {
        /// What the plugin asked, in a few words.
        action: &'static str,
    },
    /// The server said something this build cannot read.
    #[error("the mail server sent a response this build cannot read")]
    Protocol,
    /// The SMTP server did not take the mail: nothing was sent.
    #[error("the mail was not sent: {reason}")]
    NotSent {
        /// What failed, from the status code alone.
        reason: String,
    },
    /// The server lacks a capability the plugin needs.
    #[error("{0}")]
    Unsupported(&'static str),
    /// The plugin's file cannot be read.
    #[error("{path:?} is not a readable mail file: {reason}")]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// What is wrong with it, never its text: it holds the user's rules.
        reason: String,
    },
    /// The plugin's file cannot be read or written.
    #[error("{path:?}: {source}")]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// The system's reason.
        source: io::Error,
    },
}
