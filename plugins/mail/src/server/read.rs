//! The tools that read: a listing and a thread.

use std::borrow::Cow;
use std::collections::BTreeSet;

use super::args::{LIST_DEFAULT, LIST_MAX, ListArgs, ThreadArgs};
use super::{Deadline, MailServer, line};
use crate::error::MailError;
use crate::mailbox::{Attachment, Mail, Session};

/// The most mails a thread gives, the newest kept: a listing's first page,
/// twice over.
pub(crate) const THREAD_MAILS: usize = 2 * LIST_DEFAULT;
/// The most text a thread gives: the whole 32,768-token context at the
/// core's one token per three bytes, as `jarvis.websearch` keeps a page.
pub(crate) const THREAD_TEXT_BYTES: usize = 96 * 1024;

/// The mails collected for a thread, and whether sent replies could not be
/// read because the server marked no readable sent folder.
pub(super) struct Thread {
    pub(super) mails: Vec<Mail>,
    pub(super) sent_missing: bool,
}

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
        let thread = deadline
            .run(gather(session.as_mut(), &arguments.folder, arguments.uid))
            .await;
        deadline.close(session).await;
        Ok(write_thread(&thread?))
    }
}

/// The mail `uid` of `folder` and the mails of its thread there and in the
/// sent folder, oldest first, the newest [`THREAD_MAILS`] kept.
async fn gather(session: &mut dyn Session, folder: &str, uid: u32) -> Result<Thread, MailError> {
    let first = session.mails(folder, &[uid], false).await?;
    let Some(root) = first.first().map(|mail| mail.root.clone()) else {
        return Err(MailError::Invalid(format!(
            "no mail has the uid {uid} in {folder}"
        )));
    };
    // A copy: the list of places is owned.
    let mut places: Vec<(String, BTreeSet<u32>)> = vec![(folder.to_owned(), BTreeSet::from([uid]))];
    let mut sent_missing = false;
    if let Some(root) = root {
        places[0].1.extend(session.thread(folder, &root).await?);
        let folders = session.folders().await?;
        let has_sent = folders.iter().any(|f| f.sent && f.selectable);
        if let Some(sent) = folders
            .into_iter()
            .find(|f| f.sent && f.selectable && f.name != folder)
        {
            let uids: BTreeSet<u32> = session
                .thread(&sent.name, &root)
                .await?
                .into_iter()
                .collect();
            places.push((sent.name, uids));
        } else if !has_sent {
            sent_missing = true;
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
    Ok(Thread {
        mails,
        sent_missing,
    })
}

/// The most bytes of a sender's, recipients', subject or attachments line in
/// a thread: six such lines of [`THREAD_MAILS`] mails leave the texts over a
/// third of [`THREAD_TEXT_BYTES`].
const LINE_BYTES: usize = THREAD_TEXT_BYTES / (10 * THREAD_MAILS);
/// What ends a line cut to [`LINE_BYTES`].
const CUT_LINE: &str = " [cut]";
/// What ends a text cut to its share.
const CUT: &str = "\n[cut]";

/// The thread as the model reads it, within [`THREAD_TEXT_BYTES`]: every mail
/// stays, the long texts cut to an equal share of what the others leave.
pub(super) fn write_thread(thread: &Thread) -> String {
    let mails = &thread.mails;
    let subject = mails.first().map_or("", |mail| mail.subject.as_str());
    let mut text = format!(
        "Thread « {} »: {} mails, oldest first.",
        clipped(or_none(subject, "no subject")),
        mails.len()
    );
    if thread.sent_missing {
        line(
            &mut text,
            format_args!("Sent mails were not read: this server marks no readable sent folder."),
        );
    }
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
    if let Some(attachments) = attachments_line(&mail.attachments, mail.cut) {
        line(&mut head, format_args!("Attachments: {attachments}"));
    }
    head
}

/// The attachments line of a mail, within [`LINE_BYTES`] plus [`CUT_LINE`],
/// cut between two attachments when there are too many.
fn attachments_line(attachments: &[Attachment], mail_cut: bool) -> Option<String> {
    const MORE: &str = "; mail cut, more attachments may follow";
    if attachments.is_empty() && !mail_cut {
        return None;
    }
    if attachments.is_empty() {
        return Some("mail cut, attachments may follow".to_owned());
    }
    let tail = if mail_cut { MORE } else { "" };
    let budget = LINE_BYTES.saturating_sub(tail.len());
    let mut out = String::new();
    let mut clipped_any = false;
    for (index, attachment) in attachments.iter().enumerate() {
        let item = attachment_item(attachment);
        let sep = if index == 0 { "" } else { ", " };
        if out.len() + sep.len() + item.len() > budget {
            clipped_any = true;
            break;
        }
        out.push_str(sep);
        out.push_str(&item);
    }
    if clipped_any {
        out.push_str(if out.is_empty() {
            CUT_LINE.trim_start()
        } else {
            CUT_LINE
        });
    }
    out.push_str(tail);
    Some(out)
}

/// One attachment as `<name> (<size>)`, or `<name> (at least <size>)` when cut.
fn attachment_item(attachment: &Attachment) -> String {
    let name = attachment
        .name
        .as_deref()
        .map_or(Cow::Borrowed("unnamed"), |name| {
            if name.contains(['\r', '\n']) {
                Cow::Owned(name.replace(['\r', '\n'], " "))
            } else {
                Cow::Borrowed(name)
            }
        });
    let size = format_bytes(attachment.bytes);
    if attachment.cut {
        format!("{name} (at least {size})")
    } else {
        format!("{name} ({size})")
    }
}

/// `bytes` in IEC units (`512 B`, `1.5 KiB`, `2.0 MiB`).
fn format_bytes(bytes: usize) -> String {
    const KIB: usize = 1024;
    const MIB: usize = 1024 * KIB;
    const GIB: usize = 1024 * MIB;
    if bytes < KIB {
        return format!("{bytes} B");
    }
    let (whole, tenths, label) = if bytes < MIB {
        (bytes / KIB, ((bytes % KIB) * 10) / KIB, "KiB")
    } else if bytes < GIB {
        (bytes / MIB, ((bytes % MIB) * 10) / MIB, "MiB")
    } else {
        (bytes / GIB, (((bytes / KIB) % MIB) * 10) / MIB, "GiB")
    };
    format!("{whole}.{tenths} {label}")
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
