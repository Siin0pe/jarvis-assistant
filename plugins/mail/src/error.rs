//! Why a mail operation was not done, as the model reads it.
//!
//! No variant carries the password, a mail's text or a server line that
//! could quote one: a server's refusal keeps only its status and its
//! response code's name.

use std::fmt;
use std::io;

/// How a proposed server's connection is protected. A proposed mail server
/// never takes a password in clear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ProposedSecurity {
    /// TLS from the first byte.
    Tls,
    /// STARTTLS, required before the login.
    StartTls,
}

impl fmt::Display for ProposedSecurity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Tls => "TLS",
            Self::StartTls => "STARTTLS",
        })
    }
}

/// One server Thunderbird's autoconfig proposes, for the user to enter in
/// « Fonctions ».
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProposedServer {
    /// The server's host name.
    pub(crate) host: String,
    /// Its port.
    pub(crate) port: u16,
    /// How the connection to it is protected.
    pub(crate) security: ProposedSecurity,
}

impl fmt::Display for ProposedServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{} ({})", self.host, self.port, self.security)
    }
}

/// The servers Thunderbird's autoconfig found for the account's domain, only
/// those this plugin can use; nothing is used or saved until the user enters
/// them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Proposal {
    /// The IMAP server proposed, when one was found.
    pub(crate) imap: Option<ProposedServer>,
    /// The SMTP server proposed, when one was found.
    pub(crate) smtp: Option<ProposedServer>,
}

impl fmt::Display for Proposal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (imap, smtp) = (&self.imap, &self.smtp);
        if imap.is_none() && smtp.is_none() {
            return Ok(());
        }
        f.write_str(". Thunderbird's autoconfig proposes ")?;
        match (imap, smtp) {
            (Some(imap), Some(smtp)) => write!(
                f,
                "IMAP {imap} and SMTP {smtp}; the user enters them in the Mail plugin's settings, \
                 and nothing is used until then"
            ),
            (Some(imap), None) => write!(
                f,
                "IMAP {imap}; the user enters it in the Mail plugin's settings, and nothing is \
                 used until then"
            ),
            (None, Some(smtp)) => write!(
                f,
                "SMTP {smtp}; the user enters it in the Mail plugin's settings, and nothing is \
                 used until then"
            ),
            (None, None) => Ok(()),
        }
    }
}

/// A refused or failed operation.
#[derive(Debug, thiserror::Error)]
pub enum MailError {
    /// The plugin's settings name no account.
    #[error(
        "no mail account is set: the user enters their address and password in the Mail plugin's settings"
    )]
    NoAccount,
    /// The settings name no IMAP server, so no mailbox is opened.
    #[error(
        "the server of this address's provider is not known: the user enters the IMAP server, \
         and the SMTP server to send{proposed}"
    )]
    NoServer {
        /// The servers autoconfig found, as the model reads them, empty when
        /// none.
        proposed: String,
    },
    /// The settings name no SMTP server, so nothing can be sent.
    #[error(
        "no SMTP server is set: the user enters it in the Mail plugin's settings to send \
         mails{proposed}"
    )]
    NoSender {
        /// The servers autoconfig found, as the model reads them, empty when
        /// none.
        proposed: String,
    },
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
        "the mail server refused the user name or the password; the user checks them in the \
         Mail plugin's settings, where some providers ask for an app password"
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
    /// The SMTP server was given the mail and did not say it took it.
    #[error(
        "the mail may have been sent: the SMTP server did not confirm it. Do not send it again: \
         tell the user, who can ask the recipient"
    )]
    MaybeSent,
    /// The server lacks a capability the plugin needs.
    #[error("{0}")]
    Unsupported(&'static str),
}
