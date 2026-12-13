//! `mail.sort` and `mail.undo`: mails moved between folders with IMAP
//! `MOVE`, every move recorded so the sort can be put back. Nothing is
//! moved until every move of the call is checked; no mail goes to a folder
//! the server purges.

use std::collections::{BTreeMap, HashMap};

use uuid::Uuid;

use super::args::{MOVES_MAX, SortArgs, UndoArgs};
use super::{Deadline, MailServer, line};
use crate::book::{Moved, Sort};
use crate::error::MailError;
use crate::mailbox::{Folder, Session};

/// The moves of one call, by source folder then destination.
type Plan = BTreeMap<(String, String), Vec<(u32, Moved)>>;

impl MailServer {
    pub(super) async fn sort(
        &self,
        deadline: &Deadline,
        arguments: SortArgs,
    ) -> Result<String, MailError> {
        if arguments.moves.is_empty() || arguments.moves.len() > MOVES_MAX {
            return Err(MailError::Invalid(format!(
                "a sort holds 1 to {MOVES_MAX} moves"
            )));
        }
        let mut session = self.session(deadline).await?;
        let planned = deadline.run(plan(session.as_mut(), &arguments)).await;
        let plan = match planned {
            Ok(plan) => plan,
            Err(error) => {
                deadline.close(session).await;
                return Err(error);
            }
        };
        let id = Uuid::now_v7().to_string();
        let mut moved: Vec<Moved> = Vec::new();
        let mut failure = None;
        for ((from, to), mails) in plan {
            let uids: Vec<u32> = mails.iter().map(|(uid, _)| *uid).collect();
            match deadline.run(session.move_mails(&from, &uids, &to)).await {
                Ok(()) => moved.extend(mails.into_iter().map(|(_, record)| record)),
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            }
        }
        deadline.close(session).await;
        let mut text = summary(&id, &moved);
        let sort = Sort {
            id: id.clone(),
            moves: moved,
        };
        let kept = !sort.moves.is_empty();
        if let Err(error) = self
            .change(move |book| {
                book.record(sort);
                Ok(())
            })
            .await
        {
            line(
                &mut text,
                format_args!(
                    "The sort could not be recorded ({error}): mail.undo cannot put these mails back."
                ),
            );
        } else if kept {
            line(
                &mut text,
                format_args!("mail.undo with the sort {id} moves them back."),
            );
        }
        match failure {
            None => Ok(text),
            Some(error) => Err(MailError::Invalid(format!(
                "{text}\nThe other moves stopped: {error}"
            ))),
        }
    }

    pub(super) async fn undo(
        &self,
        deadline: &Deadline,
        arguments: UndoArgs,
    ) -> Result<String, MailError> {
        let book = self.book().await;
        let Some(sort) = book.sort(arguments.sort.as_deref()).cloned() else {
            return Err(MailError::Invalid(match arguments.sort {
                Some(id) => format!("no sort has the id {id:?}"),
                None => "no sort to undo".to_owned(),
            }));
        };
        let mut session = self.session(deadline).await?;
        let mut left: Vec<Moved> = Vec::new();
        let mut back = 0_usize;
        let mut lost: Vec<Moved> = Vec::new();
        let mut failure = None;
        let mut groups: BTreeMap<(String, String), Vec<Moved>> = BTreeMap::new();
        for record in sort.moves {
            groups
                .entry((record.to.clone(), record.from.clone()))
                .or_default()
                .push(record);
        }
        for ((to, from), records) in groups {
            if failure.is_some() {
                left.extend(records);
                continue;
            }
            match deadline
                .run(put_back(session.as_mut(), &to, &from, &records))
                .await
            {
                Ok((count, missing)) => {
                    back += count;
                    lost.extend(missing);
                }
                Err(error) => {
                    failure = Some(error);
                    left.extend(records);
                }
            }
        }
        deadline.close(session).await;
        let id = sort.id.clone();
        let remaining = left.clone();
        let saved = self
            .change(move |book| {
                book.settle(&id, remaining);
                Ok(())
            })
            .await;
        let mut text = format!("Put back {back} mails of the sort {}.", sort.id);
        for record in &lost {
            line(
                &mut text,
                format_args!(
                    "- « {} » is no longer in {}: left where it is.",
                    record.subject, record.to
                ),
            );
        }
        if let Err(error) = saved {
            line(
                &mut text,
                format_args!("The record could not be updated: {error}"),
            );
        }
        match failure {
            None => Ok(text),
            Some(error) => Err(MailError::Invalid(format!(
                "{text}\n{} mails were not put back: {error}",
                left.len()
            ))),
        }
    }
}

/// Checks every move and reads each mail's `Message-ID`; moves nothing.
async fn plan(session: &mut dyn Session, arguments: &SortArgs) -> Result<Plan, MailError> {
    let folders: HashMap<String, Folder> = session
        .folders()
        .await?
        .into_iter()
        .map(|folder| (folder.name.clone(), folder))
        .collect();
    let mut wanted: BTreeMap<String, Vec<(u32, String)>> = BTreeMap::new();
    for request in &arguments.moves {
        let Some(source) = folders.get(&request.folder).filter(|f| f.selectable) else {
            return Err(MailError::Invalid(format!(
                "no folder {:?}",
                request.folder
            )));
        };
        let Some(target) = folders.get(&request.to).filter(|f| f.selectable) else {
            return Err(MailError::Invalid(format!(
                "no folder {:?}: mail.folders lists the folders",
                request.to
            )));
        };
        if target.purges() {
            return Err(MailError::Invalid(format!(
                "{:?} is a trash or spam folder: a sort never moves a mail there",
                target.name
            )));
        }
        if source.name == target.name {
            continue;
        }
        wanted
            .entry(source.name.clone())
            .or_default()
            .push((request.uid, target.name.clone()));
    }
    let mut plan = Plan::new();
    for (from, requests) in wanted {
        let uids: Vec<u32> = requests.iter().map(|(uid, _)| *uid).collect();
        let mails: HashMap<u32, _> = session
            .mails(&from, &uids, false)
            .await?
            .into_iter()
            .map(|mail| (mail.uid, mail))
            .collect();
        for (uid, to) in requests {
            let Some(mail) = mails.get(&uid) else {
                return Err(MailError::Invalid(format!(
                    "no mail has the uid {uid} in {from}"
                )));
            };
            let Some(message_id) = mail.message_id.clone() else {
                return Err(MailError::Invalid(format!(
                    "the mail {uid} of {from} has no Message-ID, so a sort could not put it back: it is not moved"
                )));
            };
            plan.entry((from.clone(), to.clone())).or_default().push((
                uid,
                Moved {
                    message_id,
                    from: from.clone(),
                    to,
                    subject: mail.subject.clone(),
                },
            ));
        }
    }
    Ok(plan)
}

/// Moves `records` from `to` back to `from`; gives how many went back and
/// the ones no longer in `to`.
async fn put_back(
    session: &mut dyn Session,
    to: &str,
    from: &str,
    records: &[Moved],
) -> Result<(usize, Vec<Moved>), MailError> {
    let mut uids = Vec::new();
    let mut missing = Vec::new();
    for record in records {
        match session.find(to, &record.message_id).await? {
            Some(uid) => uids.push(uid),
            None => missing.push(record.clone()),
        }
    }
    session.move_mails(to, &uids, from).await?;
    Ok((uids.len(), missing))
}

fn summary(id: &str, moved: &[Moved]) -> String {
    if moved.is_empty() {
        return "No mail moved.".to_owned();
    }
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for record in moved {
        *counts.entry(record.to.as_str()).or_default() += 1;
    }
    let mut text = format!("Sort {id}: {} mails moved.", moved.len());
    for (to, count) in counts {
        line(&mut text, format_args!("- {count} into {to}"));
    }
    text
}
