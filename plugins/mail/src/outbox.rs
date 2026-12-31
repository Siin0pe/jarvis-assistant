//! What sends a mail: a port, so the server's tools are tested on a fake and
//! SMTP (`smtp.rs`) is one way to send among others.

use async_trait::async_trait;
use serde::Deserialize;

use crate::error::MailError;

/// The most recipients of one mail, `To` and `Cc` together.
pub(crate) const RECIPIENTS_MAX: usize = 20;
/// The longest subject, in characters.
pub(crate) const SUBJECT_MAX_CHARS: usize = 400;
/// The longest text, in bytes: a thread's text.
pub(crate) const BODY_MAX_BYTES: usize = 96 * 1024;

/// One recipient of a mail: its address and, when given, its name.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Person {
    #[serde(default)]
    pub(crate) name: Option<String>,
    pub(crate) email: String,
}

/// A mail to send, as the user approved it on the card.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Outgoing {
    /// The recipients, one person each.
    pub(crate) to: Vec<Person>,
    /// The copies, one person each; empty for none.
    pub(crate) cc: Vec<Person>,
    /// The subject.
    pub(crate) subject: String,
    /// The text, plain.
    pub(crate) body: String,
    /// The `Message-ID` it answers, without angle brackets.
    pub(crate) in_reply_to: Option<String>,
    /// The thread's ids, oldest first, the answered mail's last.
    pub(crate) references: Vec<String>,
}

impl Outgoing {
    /// Checks the bounds the SMTP side does not: a subject and a text of
    /// a reasonable size.
    ///
    /// # Errors
    ///
    /// [`MailError::Invalid`] saying which bound is passed.
    pub(crate) fn check(&self) -> Result<(), MailError> {
        if self.to.is_empty() {
            return Err(MailError::Invalid("a mail needs a recipient".to_owned()));
        }
        if self.subject.chars().count() > SUBJECT_MAX_CHARS {
            return Err(MailError::Invalid(format!(
                "a subject holds {SUBJECT_MAX_CHARS} characters at most"
            )));
        }
        if self.subject.contains(['\r', '\n']) {
            return Err(MailError::Invalid("a subject holds one line".to_owned()));
        }
        if self.body.len() > BODY_MAX_BYTES {
            return Err(MailError::Invalid(format!(
                "a mail's text holds {} KiB at most",
                BODY_MAX_BYTES / 1024
            )));
        }
        Ok(())
    }
}

/// A mail the server accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sent {
    /// The recipients it went to, `To` and `Cc`.
    pub(crate) recipients: Vec<String>,
}

/// Sends mails from the account.
#[async_trait]
pub(crate) trait Outbox: Send + Sync {
    /// Sends `mail` once, never again on its own. A failure means the server
    /// did not take it, except [`MailError::MaybeSent`]: it was given the
    /// mail and did not say.
    async fn send(&self, mail: &Outgoing) -> Result<Sent, MailError>;
}

#[cfg(test)]
mod tests {
    use super::{BODY_MAX_BYTES, Outgoing, Person, SUBJECT_MAX_CHARS};

    #[test]
    fn a_mail_needs_a_recipient_one_subject_line_and_a_bounded_text() {
        let mail = Outgoing {
            to: vec![Person {
                name: None,
                email: "paul@example.org".into(),
            }],
            subject: "Devis".into(),
            body: "Bonjour".into(),
            ..Outgoing::default()
        };
        assert!(mail.check().is_ok());
        for bad in [
            Outgoing {
                to: Vec::new(),
                ..mail.clone()
            },
            Outgoing {
                subject: "Devis\r\nBcc: tous@example.org".into(),
                ..mail.clone()
            },
            Outgoing {
                subject: "x".repeat(SUBJECT_MAX_CHARS + 1),
                ..mail.clone()
            },
            Outgoing {
                body: "x".repeat(BODY_MAX_BYTES + 1),
                ..mail
            },
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
    }
}
