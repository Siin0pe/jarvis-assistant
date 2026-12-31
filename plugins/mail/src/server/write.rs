//! The tool that sends a mail, which the gate asks on a card each time
//! (`ask = "each-time"`).

use super::args::{ReplyArg, SendArgs};
use super::{Deadline, MailServer};
use crate::error::MailError;
use crate::mailbox::Mail;
use crate::outbox::Outgoing;

impl MailServer {
    pub(super) async fn send(
        &self,
        deadline: &Deadline,
        arguments: SendArgs,
    ) -> Result<String, MailError> {
        let outbox = self.outbox(deadline).await?;
        let mut mail = Outgoing {
            to: arguments.to,
            cc: arguments.cc,
            subject: arguments.subject,
            body: arguments.body,
            ..Outgoing::default()
        };
        mail.check()?;
        if let Some(reply) = &arguments.reply {
            let answered = self.answered(deadline, reply).await?;
            if let Some(id) = answered.message_id {
                mail.references = answered.references;
                if mail.references.last() != Some(&id) {
                    mail.references.push(id.clone());
                }
                mail.in_reply_to = Some(id);
            }
        }
        // A call out of time while the mail is being sent does not know
        // whether it left.
        let sent = deadline
            .run(outbox.send(&mail))
            .await
            .map_err(|error| match error {
                MailError::Slow { .. } => MailError::MaybeSent,
                other => other,
            })?;
        Ok(format!(
            "Mail « {} » sent to {}.",
            mail.subject,
            sent.recipients.join(", ")
        ))
    }

    /// The mail `reply` names, its headers read.
    async fn answered(&self, deadline: &Deadline, reply: &ReplyArg) -> Result<Mail, MailError> {
        let mut session = self.session(deadline).await?;
        let mails = deadline
            .run(session.mails(&reply.folder, &[reply.uid], false))
            .await;
        deadline.close(session).await;
        mails?.into_iter().next().ok_or_else(|| {
            MailError::Invalid(format!(
                "no mail has the uid {} in {}",
                reply.uid, reply.folder
            ))
        })
    }
}
