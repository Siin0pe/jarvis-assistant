//! The tools that read: the folders, a listing, a thread, and the rules,
//! with the two that change the rules.

use std::collections::BTreeSet;

use uuid::Uuid;

use super::args::{
    LIST_DEFAULT, LIST_MAX, ListArgs, NoArgs, RuleAddArgs, RuleRemoveArgs, ThreadArgs,
};
use super::{Deadline, MailServer, line};
use crate::error::MailError;
use crate::mailbox::{Mail, Role, Session};

/// The most mails a thread gives, the newest kept: a listing's first page,
/// twice over.
pub(crate) const THREAD_MAILS: usize = 2 * LIST_DEFAULT;
/// The most text a thread gives: the whole 32,768-token context at the
/// core's one token per three bytes, as `jarvis.websearch` keeps a page.
pub(crate) const THREAD_TEXT_BYTES: usize = 96 * 1024;

impl MailServer {
    pub(super) async fn folders(
        &self,
        deadline: &Deadline,
        _: NoArgs,
    ) -> Result<String, MailError> {
        let mut session = self.session(deadline).await?;
        let folders = deadline.run(session.folders()).await;
        deadline.close(session).await;
        let mut text = String::from("Folders:");
        for folder in folders? {
            let note = match (folder.selectable, folder.purges(), folder.role) {
                (false, _, _) => " (holds only other folders)",
                (true, true, _) => " (trash or spam: never a sort's destination)",
                (true, false, Some(Role::Sent)) => " (sent mails)",
                (true, false, Some(Role::Drafts)) => " (drafts)",
                (true, false, Some(Role::Archive)) => " (archive)",
                (true, false, Some(Role::All | Role::Flagged)) => " (a view of other folders)",
                (true, false, _) => "",
            };
            line(&mut text, format_args!("- {}{note}", folder.name));
        }
        Ok(text)
    }

    pub(super) async fn list(
        &self,
        deadline: &Deadline,
        arguments: ListArgs,
    ) -> Result<String, MailError> {
        let limit = arguments.limit.unwrap_or(LIST_DEFAULT);
        if !(1..=LIST_MAX).contains(&limit) {
            return Err(MailError::Invalid(format!(
                "a listing gives 1 to {LIST_MAX} mails"
            )));
        }
        let mut session = self.session(deadline).await?;
        let mails = deadline
            .run(session.recent(&arguments.folder, limit, arguments.unread))
            .await;
        deadline.close(session).await;
        let mails = mails?;
        let unread = if arguments.unread { "unread " } else { "" };
        if mails.is_empty() {
            return Ok(format!("No {unread}mail in {}.", arguments.folder));
        }
        let mut text = format!(
            "{} {unread}mails in {}, newest first:",
            mails.len(),
            arguments.folder
        );
        for mail in &mails {
            let state = if mail.seen { "read" } else { "unread" };
            line(
                &mut text,
                format_args!(
                    "- uid {} · {state} · {} · From: {} · Subject: {}",
                    mail.uid,
                    or_none(&mail.date, "no date"),
                    or_none(&mail.from, "unknown sender"),
                    or_none(&mail.subject, "no subject"),
                ),
            );
        }
        Ok(text)
    }

    pub(super) async fn thread(
        &self,
        deadline: &Deadline,
        arguments: ThreadArgs,
    ) -> Result<String, MailError> {
        let mut session = self.session(deadline).await?;
        let mails = deadline
            .run(gather(session.as_mut(), &arguments.folder, arguments.uid))
            .await;
        deadline.close(session).await;
        Ok(write_thread(&mails?))
    }

    pub(super) async fn rules(&self, _: NoArgs) -> Result<String, MailError> {
        let book = self.book().await;
        if book.rules.is_empty() {
            return Ok("No sorting rule.".to_owned());
        }
        let mut text = String::from("Sorting rules:");
        for rule in &book.rules {
            line(&mut text, format_args!("- {}: {}", rule.id, rule.text));
        }
        Ok(text)
    }

    pub(super) async fn rule_add(&self, arguments: RuleAddArgs) -> Result<String, MailError> {
        let id = Uuid::now_v7().to_string();
        self.change(move |book| {
            let rule = book.add_rule(id, &arguments.text)?;
            Ok(format!("Rule {} added: {}", rule.id, rule.text))
        })
        .await
    }

    pub(super) async fn rule_remove(&self, arguments: RuleRemoveArgs) -> Result<String, MailError> {
        self.change(move |book| {
            let rule = book.remove_rule(&arguments.id)?;
            Ok(format!("Rule {} removed: {}", rule.id, rule.text))
        })
        .await
    }
}

/// The mail `uid` of `folder` and the mails of its thread there and in the
/// sent folder, oldest first, the newest [`THREAD_MAILS`] kept.
async fn gather(session: &mut dyn Session, folder: &str, uid: u32) -> Result<Vec<Mail>, MailError> {
    let first = session.mails(folder, &[uid], false).await?;
    let Some(root) = first.first().map(|mail| mail.root.clone()) else {
        return Err(MailError::Invalid(format!(
            "no mail has the uid {uid} in {folder}"
        )));
    };
    let mut places: Vec<(String, BTreeSet<u32>)> = vec![(folder.to_owned(), BTreeSet::from([uid]))];
    if let Some(root) = root {
        places[0].1.extend(session.thread(folder, &root).await?);
        let sent = session
            .folders()
            .await?
            .into_iter()
            .find(|f| f.role == Some(Role::Sent) && f.selectable && f.name != folder);
        if let Some(sent) = sent {
            let uids: BTreeSet<u32> = session
                .thread(&sent.name, &root)
                .await?
                .into_iter()
                .collect();
            places.push((sent.name, uids));
        }
    }
    let mut mails = Vec::new();
    for (place, uids) in places {
        let newest: Vec<u32> = uids.iter().rev().take(THREAD_MAILS).copied().collect();
        mails.extend(session.mails(&place, &newest, true).await?);
    }
    mails.sort_by_key(|mail| (mail.timestamp.unwrap_or(i64::MIN), mail.uid));
    let extra = mails.len().saturating_sub(THREAD_MAILS);
    mails.drain(..extra);
    Ok(mails)
}

/// The thread as the model reads it, cut at [`THREAD_TEXT_BYTES`].
fn write_thread(mails: &[Mail]) -> String {
    let subject = mails.first().map_or("", |mail| mail.subject.as_str());
    let mut text = format!(
        "Thread « {} »: {} mails, oldest first.",
        or_none(subject, "no subject"),
        mails.len()
    );
    for (index, mail) in mails.iter().enumerate() {
        line(
            &mut text,
            format_args!(
                "\n[{}] {} uid {} · {} · From: {} · To: {}\nSubject: {}\n{}",
                index + 1,
                mail.folder,
                mail.uid,
                or_none(&mail.date, "no date"),
                or_none(&mail.from, "unknown sender"),
                or_none(&mail.to, "no recipient"),
                or_none(&mail.subject, "no subject"),
                mail.text.as_deref().unwrap_or_default().trim(),
            ),
        );
        if text.len() > THREAD_TEXT_BYTES {
            let mut end = THREAD_TEXT_BYTES;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
            line(
                &mut text,
                format_args!(
                    "[cut: the thread's text goes past {} KiB]",
                    THREAD_TEXT_BYTES / 1024
                ),
            );
            break;
        }
    }
    text
}

fn or_none<'a>(value: &'a str, none: &'a str) -> &'a str {
    if value.trim().is_empty() { none } else { value }
}
