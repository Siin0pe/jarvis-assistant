//! The tools that read: a listing and a thread.

use std::borrow::Cow;
use std::collections::BTreeSet;

use super::args::{LIST_DEFAULT, LIST_MAX, ListArgs, ThreadArgs};
use super::{Deadline, MailServer, line};
use crate::error::MailError;
use crate::mailbox::{Mail, Session};

/// The most mails a thread gives, the newest kept: a listing's first page,
/// twice over.
pub(crate) const THREAD_MAILS: usize = 2 * LIST_DEFAULT;
/// The most text a thread gives: the whole 32,768-token context at the
/// core's one token per three bytes, as `jarvis.websearch` keeps a page.
pub(crate) const THREAD_TEXT_BYTES: usize = 96 * 1024;

impl MailServer {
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
                    clipped_people(or_none(&mail.from, "unknown sender")),
                    clipped(or_none(&mail.subject, "no subject")),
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
            .find(|f| f.sent && f.selectable && f.name != folder);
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

/// The most bytes of a sender's, recipients' or subject line in a thread:
/// five such lines of [`THREAD_MAILS`] mails leave the texts over a third of
/// [`THREAD_TEXT_BYTES`].
const LINE_BYTES: usize = THREAD_TEXT_BYTES / (8 * THREAD_MAILS);
/// What ends a line cut to [`LINE_BYTES`].
const CUT_LINE: &str = " [cut]";
/// What ends a text cut to its share.
const CUT: &str = "\n[cut]";

/// The thread as the model reads it, within [`THREAD_TEXT_BYTES`]: every mail
/// stays, the long texts cut to an equal share of what the others leave.
pub(super) fn write_thread(mails: &[Mail]) -> String {
    let subject = mails.first().map_or("", |mail| mail.subject.as_str());
    let mut text = format!(
        "Thread « {} »: {} mails, oldest first.",
        clipped(or_none(subject, "no subject")),
        mails.len()
    );
    let heads: Vec<String> = mails.iter().enumerate().map(head).collect();
    let bodies: Vec<&str> = mails
        .iter()
        .map(|mail| mail.text.as_deref().unwrap_or_default().trim())
        .collect();
    let spent: usize = heads.iter().map(|head| head.len() + CUT.len() + 2).sum();
    let most = share(
        bodies.iter().copied().map(str::len).collect(),
        THREAD_TEXT_BYTES.saturating_sub(text.len() + spent),
    );
    for (head, body) in heads.iter().zip(bodies) {
        if body.len() > most {
            let kept = cut_text(body, most);
            line(&mut text, format_args!("{head}\n{kept}{CUT}"));
        } else {
            line(&mut text, format_args!("{head}\n{body}"));
        }
    }
    text
}

/// The lines before a mail's text.
fn head((index, mail): (usize, &Mail)) -> String {
    let mut head = format!(
        "\n[{}] {} uid {} · {} · From: {} · To: {}",
        index + 1,
        mail.folder,
        mail.uid,
        or_none(&mail.date, "no date"),
        clipped_people(or_none(&mail.from, "unknown sender")),
        clipped_people(or_none(&mail.to, "no recipient")),
    );
    if !mail.cc.is_empty() {
        line(&mut head, format_args!("Cc: {}", clipped_people(&mail.cc)));
    }
    if !mail.reply_to.is_empty() {
        line(
            &mut head,
            format_args!("Reply-To: {}", clipped_people(&mail.reply_to)),
        );
    }
    line(
        &mut head,
        format_args!("Subject: {}", clipped(or_none(&mail.subject, "no subject"))),
    );
    head
}

/// `value` within [`LINE_BYTES`], marked when cut.
fn clipped(value: &str) -> Cow<'_, str> {
    if value.len() <= LINE_BYTES {
        return Cow::Borrowed(value);
    }
    let kept = &value[..value.floor_char_boundary(LINE_BYTES)];
    Cow::Owned(format!("{kept}{CUT_LINE}"))
}

/// The same for a line of people, cut between two of them: an address shown
/// in part could pass for another one, and be written to.
fn clipped_people(people: &str) -> Cow<'_, str> {
    if people.len() <= LINE_BYTES {
        return Cow::Borrowed(people);
    }
    let kept = &people[..people.floor_char_boundary(LINE_BYTES)];
    let whole = kept.rfind(", ").map_or("", |end| &kept[..end]);
    Cow::Owned(format!("{whole}{CUT_LINE}"))
}

/// The first `most` bytes of `body` at most, without an address cut short at
/// the end.
pub(super) fn cut_text(body: &str, most: usize) -> &str {
    let kept = &body[..body.floor_char_boundary(most)];
    match kept.rsplit_once(char::is_whitespace) {
        Some((before, last)) if last.contains('@') => before,
        _ => kept,
    }
}

/// The most bytes each of texts this long keeps so they hold in `budget`
/// together: the short ones whole, the long ones an equal share of the rest.
fn share(mut lengths: Vec<usize>, budget: usize) -> usize {
    lengths.sort_unstable();
    let mut left = budget;
    for (index, length) in lengths.iter().enumerate() {
        let fair = left / (lengths.len() - index);
        if *length > fair {
            return fair;
        }
        left -= length;
    }
    usize::MAX
}

fn or_none<'a>(value: &'a str, none: &'a str) -> &'a str {
    if value.trim().is_empty() { none } else { value }
}
