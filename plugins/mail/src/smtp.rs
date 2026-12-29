//! Sending over SMTP with `lettre`: implicit TLS (RFC 8314) or STARTTLS
//! required, as the account's [`Security`] says, the server's certificate
//! checked by the system's TLS; the account's user name and password log in.
//!
//! `lettre`'s asynchronous transport bounds the TCP connection only, not the
//! commands and their replies, so each step is bounded here. The login is
//! tried on a connection of its own first: a failure there hands the server
//! no mail, so it is told apart from a mail that may have left.

use std::str::FromStr;
use std::time::Duration;

use async_trait::async_trait;
use lettre::message::header::ContentType;
use lettre::message::{Mailbox as Address, MessageBuilder};
use lettre::transport::smtp::authentication::{Credentials, Mechanism};
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use tokio::time::{Instant, timeout_at};

use crate::account::{Account, Password, Security, Sender};
use crate::error::MailError;
use crate::outbox::{Outbox, Outgoing, RECIPIENTS_MAX, Sent};

/// How long the login and the sending may take together: within a call's
/// time.
const EXCHANGE_LIMIT: Duration = Duration::from_secs(20);

/// The account's SMTP server.
pub(crate) struct SmtpOutbox {
    sender: Sender,
    username: String,
    password: Password,
    /// [`EXCHANGE_LIMIT`], shorter in the tests.
    limit: Duration,
    /// The test server's root certificate (DER), trusted beside the
    /// system's.
    #[cfg(test)]
    root: Option<Vec<u8>>,
}

impl SmtpOutbox {
    /// The outbox of `account`, when its SMTP server is set.
    pub(crate) fn new(account: &Account) -> Option<Self> {
        Some(Self {
            sender: account.sender.clone()?,
            username: account.username.clone(),
            password: account.password.clone(),
            limit: EXCHANGE_LIMIT,
            #[cfg(test)]
            root: None,
        })
    }

    /// An outbox to the tests' server, without TLS.
    #[cfg(test)]
    pub(crate) fn plain(account: &Account) -> Option<Self> {
        Self::new(account).map(|mut outbox| {
            outbox.sender.security = Security::Plain;
            outbox
        })
    }

    /// The server's certificate checked against the system's trust store.
    fn tls(&self) -> Result<TlsParameters, MailError> {
        let failed =
            |error: lettre::transport::smtp::Error| MailError::Tls(std::io::Error::other(error));
        let builder = TlsParameters::builder(self.sender.host.clone());
        #[cfg(test)]
        let builder = match &self.root {
            Some(der) => builder.add_root_certificate(
                lettre::transport::smtp::client::Certificate::from_der(der.clone())
                    .map_err(failed)?,
            ),
            None => builder,
        };
        builder.build().map_err(failed)
    }

    fn transport(&self) -> Result<AsyncSmtpTransport<Tokio1Executor>, MailError> {
        let tls = match self.sender.security {
            Security::Implicit => Tls::Wrapper(self.tls()?),
            Security::StartTls => Tls::Required(self.tls()?),
            #[cfg(test)]
            Security::Plain => Tls::None,
        };
        Ok(
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(self.sender.host.clone())
                .port(self.sender.port)
                .tls(tls)
                .credentials(Credentials::new(
                    self.username.clone(),
                    self.password.expose().to_owned(),
                ))
                .authentication(vec![Mechanism::Plain, Mechanism::Login])
                .timeout(Some(self.limit))
                .build(),
        )
    }

    /// The message `mail` becomes, from the account's address.
    fn message(&self, mail: &Outgoing) -> Result<(Message, Vec<String>), MailError> {
        let from = Address::from_str(&self.sender.address).map_err(|error| {
            MailError::Invalid(format!("the address setting is not usable: {error}"))
        })?;
        let to = recipients(&mail.to)?;
        let cc = recipients(&mail.cc)?;
        if to.len() + cc.len() > RECIPIENTS_MAX {
            return Err(MailError::Invalid(format!(
                "a mail goes to {RECIPIENTS_MAX} recipients at most, copies included"
            )));
        }
        let domain = from.email.domain().to_owned();
        let mut builder: MessageBuilder = Message::builder()
            .from(from)
            .subject(mail.subject.clone())
            .message_id(Some(format!("<{}@{domain}>", uuid::Uuid::now_v7())))
            .date_now();
        let mut sent_to = Vec::with_capacity(to.len() + cc.len());
        for address in to {
            sent_to.push(address.email.to_string());
            builder = builder.to(address);
        }
        for address in cc {
            sent_to.push(address.email.to_string());
            builder = builder.cc(address);
        }
        if let Some(id) = &mail.in_reply_to {
            builder = builder.in_reply_to(format!("<{id}>"));
        }
        if !mail.references.is_empty() {
            let ids: Vec<String> = mail.references.iter().map(|id| format!("<{id}>")).collect();
            builder = builder.references(ids.join(" "));
        }
        let message = builder
            .header(ContentType::TEXT_PLAIN)
            .body(mail.body.clone())
            .map_err(|error| MailError::Invalid(format!("the mail cannot be written: {error}")))?;
        Ok((message, sent_to))
    }
}

#[async_trait]
impl Outbox for SmtpOutbox {
    async fn send(&self, mail: &Outgoing) -> Result<Sent, MailError> {
        mail.check()?;
        let (message, recipients) = self.message(mail)?;
        let transport = self.transport()?;
        let until = Instant::now() + self.limit;
        match timeout_at(until, transport.test_connection()).await {
            Ok(Ok(true)) => {}
            Ok(Ok(false)) | Err(_) => {
                return Err(self.no_session("the SMTP server did not answer"));
            }
            Ok(Err(error)) if error.status().is_some() => return Err(self.refused(&error)),
            // `lettre` reports a refused certificate as a connection error,
            // like a server that cannot be reached.
            Ok(Err(_)) => {
                return Err(self.no_session(
                    "no session could be opened with the SMTP server, or its certificate \
                     was refused",
                ));
            }
        }
        match timeout_at(until, transport.send(message)).await {
            Ok(Ok(_)) => Ok(Sent { recipients }),
            // A reply code, or a failure before the first command: the
            // server did not take the mail.
            Ok(Err(error)) if error.status().is_some() || error.is_client() || error.is_tls() => {
                Err(self.refused(&error))
            }
            Ok(Err(_)) | Err(_) => Err(MailError::MaybeSent),
        }
    }
}

impl SmtpOutbox {
    /// The login's try failed without a reply code: `what` happened, and the
    /// encryption or the port set may be the wrong one. Never the server's
    /// text.
    fn no_session(&self, what: &str) -> MailError {
        MailError::NotSent {
            reason: format!(
                "{what} ({}:{}); the user checks the SMTP encryption and port in the Mail \
                 plugin's settings",
                self.sender.host, self.sender.port
            ),
        }
    }

    /// Why the server did not take a mail, from the error's kind and status
    /// code: never the server's text, which could quote the mail.
    fn refused(&self, error: &lettre::transport::smtp::Error) -> MailError {
        let code = error.status().map(|code| code.to_string());
        // 534: Gmail's answer to an account password where it takes an app one.
        if matches!(code.as_deref(), Some("534" | "535")) {
            return MailError::Login;
        }
        let code = code.map_or_else(String::new, |code| format!(" (code {code})"));
        let reason = if error.is_tls() {
            "the SMTP server's TLS connection failed".to_owned()
        } else if error.is_permanent() {
            format!("the SMTP server refused it{code}")
        } else if error.is_transient() {
            format!("the SMTP server refused it for now{code}; it can be sent again later")
        } else if error.is_client() {
            "the mail could not be written for the SMTP server".to_owned()
        } else {
            format!(
                "the SMTP server {}:{} could not be reached or closed the connection",
                self.sender.host, self.sender.port
            )
        };
        MailError::NotSent { reason }
    }
}

/// The addresses of `text`, comma separated, `Name <address>` or
/// `address`. Each piece holds exactly one address, so the mail goes to
/// what the card showed and to nothing more.
fn recipients(text: &str) -> Result<Vec<Address>, MailError> {
    let mut addresses = Vec::new();
    for piece in split(text) {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        let refused = || MailError::Invalid(format!("{piece:?} is not one mail address"));
        let address = Address::from_str(piece).map_err(|error| {
            MailError::Invalid(format!("{piece:?} is not one mail address: {error}"))
        })?;
        // A quoted local part can hide a second address from the core's guard.
        if piece.matches('@').count() != 1
            || address.email.user().contains('"')
            || !piece.contains(&address.email.to_string())
        {
            return Err(refused());
        }
        addresses.push(address);
    }
    Ok(addresses)
}

/// `text` cut at each comma that is outside quotes and angle brackets.
fn split(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let (mut quoted, mut bracketed, mut start) = (false, false, 0);
    for (at, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '<' if !quoted => bracketed = true,
            '>' if !quoted => bracketed = false,
            ',' | ';' if !quoted && !bracketed => {
                pieces.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    pieces.push(&text[start..]);
    pieces
}

#[cfg(test)]
mod tests;
