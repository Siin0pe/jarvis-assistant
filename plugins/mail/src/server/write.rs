//! The tools that write: the templates, a draft built from them or from a
//! mail to answer, and the mail sent, which the gate asks on a card each
//! time (`send_mail`).

use uuid::Uuid;

use super::args::{DraftArgs, NoArgs, ReplyArg, SendArgs, TemplateAddArgs, TemplateRemoveArgs};
use super::{Deadline, MailServer, line};
use crate::error::MailError;
use crate::mailbox::Mail;
use crate::outbox::Outgoing;
use crate::template::Template;

impl MailServer {
    pub(super) async fn templates(&self, _: NoArgs) -> Result<String, MailError> {
        let book = self.book().await;
        if book.templates.is_empty() {
            return Ok("No writing template.".to_owned());
        }
        let mut text = String::from("Writing templates:");
        for template in &book.templates {
            let fields = template.fields();
            let fields = if fields.is_empty() {
                "no field".to_owned()
            } else {
                format!("fields: {}", fields.join(", "))
            };
            line(
                &mut text,
                format_args!(
                    "- id {} · « {} » · {fields}\n  Subject: {}\n  Text: {}",
                    template.id,
                    template.name,
                    template.subject,
                    template.body.replace('\n', "\n  ")
                ),
            );
        }
        Ok(text)
    }

    pub(super) async fn template_add(
        &self,
        arguments: TemplateAddArgs,
    ) -> Result<String, MailError> {
        let template = Template::new(
            Uuid::now_v7().to_string(),
            &arguments.name,
            &arguments.subject,
            &arguments.body,
        )?;
        self.change(move |book| {
            let added = book.add_template(template)?;
            let fields = added.fields();
            Ok(if fields.is_empty() {
                format!(
                    "Template « {} » added, id {}, with no field.",
                    added.name, added.id
                )
            } else {
                format!(
                    "Template « {} » added, id {}, with the fields {}.",
                    added.name,
                    added.id,
                    fields.join(", ")
                )
            })
        })
        .await
    }

    pub(super) async fn template_remove(
        &self,
        arguments: TemplateRemoveArgs,
    ) -> Result<String, MailError> {
        self.change(move |book| {
            let removed = book.remove_template(&arguments.id)?;
            Ok(format!("Template « {} » removed.", removed.name))
        })
        .await
    }

    pub(super) async fn draft(
        &self,
        deadline: &Deadline,
        arguments: DraftArgs,
    ) -> Result<String, MailError> {
        let filled = match (&arguments.template, arguments.fields.is_empty()) {
            (Some(id), _) => {
                if arguments.body.is_some() {
                    return Err(MailError::Invalid(
                        "a draft takes a template or a text, not both".to_owned(),
                    ));
                }
                let book = self.book().await;
                Some(book.template(id)?.fill(&arguments.fields)?)
            }
            (None, false) => {
                return Err(MailError::Invalid(
                    "fields fill a template: name one with template".to_owned(),
                ));
            }
            (None, true) => None,
        };
        let answered = match &arguments.reply {
            Some(reply) => Some(self.answered(deadline, reply).await?),
            None => None,
        };
        let (template_subject, template_body) = filled.unzip();
        let body = arguments
            .body
            .or(template_body)
            .filter(|body| !body.trim().is_empty())
            .ok_or_else(|| {
                MailError::Invalid("a draft needs a text: body, or a template".to_owned())
            })?;
        let to = arguments.to.or_else(|| {
            answered.as_ref().map(|mail| {
                if mail.reply_to.is_empty() {
                    mail.from.clone()
                } else {
                    mail.reply_to.clone()
                }
            })
        });
        let subject = arguments
            .subject
            .or_else(|| answered.as_ref().map(|mail| answer_subject(&mail.subject)))
            .or(template_subject)
            .unwrap_or_default();
        let cc = arguments.cc.unwrap_or_default();

        let mut text = String::from("Draft, not sent:");
        line(
            &mut text,
            format_args!(
                "To: {}",
                to.as_deref()
                    .unwrap_or("(nobody yet: the user names the recipient)")
            ),
        );
        if !cc.trim().is_empty() {
            line(&mut text, format_args!("Cc: {cc}"));
        }
        line(&mut text, format_args!("Subject: {subject}"));
        if let (Some(mail), Some(reply)) = (&answered, &arguments.reply) {
            line(
                &mut text,
                format_args!(
                    "Answers: « {} » from {} (uid {} in {})",
                    mail.subject, mail.from, reply.uid, reply.folder
                ),
            );
        }
        text.push_str("\n\n");
        text.push_str(&body);
        let reply = arguments.reply.as_ref().map_or_else(String::new, |reply| {
            format!(
                ", and reply {{ folder: {:?}, uid: {} }} so it answers in the thread",
                reply.folder, reply.uid
            )
        });
        line(
            &mut text,
            format_args!(
                "\nShow this draft to the user. Once they agree, mail.send with these fields{reply} sends it; the user approves each mail on a card."
            ),
        );
        Ok(text)
    }

    pub(super) async fn send(
        &self,
        deadline: &Deadline,
        arguments: SendArgs,
    ) -> Result<String, MailError> {
        let outbox = self.outbox()?;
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
        let sent = deadline.run(outbox.send(&mail)).await?;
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

/// The subject of an answer: `Re: ` before the subject, once.
fn answer_subject(subject: &str) -> String {
    let trimmed = subject.trim();
    let already = trimmed
        .get(..3)
        .is_some_and(|start| start.eq_ignore_ascii_case("re:"));
    if already {
        trimmed.to_owned()
    } else {
        format!("Re: {trimmed}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_s_subject_starts_with_re_once() {
        assert_eq!(answer_subject("Devis"), "Re: Devis");
        assert_eq!(answer_subject("RE: Devis"), "RE: Devis");
        assert_eq!(answer_subject(" re:Devis "), "re:Devis");
        assert_eq!(answer_subject(""), "Re: ");
    }
}
