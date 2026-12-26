//! The tools on a simulated mailbox and outbox: a listing, a thread, a mail
//! sent as an answer, and what sends nothing.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use super::args::{ListArgs, ReplyArg, SendArgs, ThreadArgs};
use super::read::{THREAD_TEXT_BYTES, cut_text, write_thread};
use super::{Deadline, MailServer, tools};
use crate::error::MailError;
use crate::mailbox::{Folder, Mail, Mailbox, Session};
use crate::names::MailTool;
use crate::outbox::{Outbox, Outgoing, Sent};

/// Folders by name: whether each holds the sent mails, and its mails.
#[derive(Clone)]
struct FakeMailbox(Arc<BTreeMap<String, (bool, Vec<Mail>)>>);

#[async_trait]
impl Mailbox for FakeMailbox {
    async fn open(&self) -> Result<Box<dyn Session>, MailError> {
        Ok(Box::new(self.clone()))
    }
}

#[async_trait]
impl Session for FakeMailbox {
    async fn folders(&mut self) -> Result<Vec<Folder>, MailError> {
        Ok(self
            .0
            .iter()
            .map(|(name, (sent, _))| Folder {
                name: name.clone(),
                sent: *sent,
                selectable: true,
            })
            .collect())
    }

    async fn recent(
        &mut self,
        folder: &str,
        limit: usize,
        unread_only: bool,
    ) -> Result<Vec<Mail>, MailError> {
        let mut mails: Vec<Mail> = self.0[folder]
            .1
            .iter()
            .filter(|m| !unread_only || !m.seen)
            .cloned()
            .collect();
        mails.sort_by_key(|m| std::cmp::Reverse(m.uid));
        mails.truncate(limit);
        Ok(mails)
    }

    async fn mails(
        &mut self,
        folder: &str,
        uids: &[u32],
        with_text: bool,
    ) -> Result<Vec<Mail>, MailError> {
        Ok(self.0[folder]
            .1
            .iter()
            .filter(|m| uids.contains(&m.uid))
            .map(|m| Mail {
                text: if with_text { m.text.clone() } else { None },
                ..m.clone()
            })
            .collect())
    }

    async fn thread(&mut self, folder: &str, root: &str) -> Result<Vec<u32>, MailError> {
        Ok(self.0[folder]
            .1
            .iter()
            .filter(|m| m.root.as_deref() == Some(root))
            .map(|m| m.uid)
            .collect())
    }

    async fn close(self: Box<Self>) {}
}

fn mail(folder: &str, uid: u32, id: &str, root: &str, subject: &str, at: i64) -> Mail {
    Mail {
        folder: folder.to_owned(),
        uid,
        seen: false,
        from: "Paul <paul@example.org>".to_owned(),
        to: "ana@example.org".to_owned(),
        date: format!("t{at}"),
        timestamp: Some(at),
        subject: subject.to_owned(),
        message_id: Some(id.to_owned()),
        root: Some(root.to_owned()),
        text: Some(format!("text of {subject}")),
        ..Mail::default()
    }
}

fn mailbox() -> FakeMailbox {
    FakeMailbox(Arc::new(BTreeMap::from([
        (
            "INBOX".to_owned(),
            (
                false,
                vec![
                    mail("INBOX", 1, "root@x", "root@x", "Réunion", 10),
                    mail("INBOX", 2, "bill@x", "bill@x", "Facture EDF", 20),
                    mail("INBOX", 4, "re2@x", "root@x", "Re: Réunion", 50),
                ],
            ),
        ),
        (
            "Envoyés".to_owned(),
            (
                true,
                vec![mail("Envoyés", 9, "re1@x", "root@x", "Re: Réunion", 40)],
            ),
        ),
    ])))
}

/// Records each mail it is asked to send.
#[derive(Clone, Default)]
struct FakeOutbox(Arc<Mutex<Vec<Outgoing>>>);

#[async_trait]
impl Outbox for FakeOutbox {
    async fn send(&self, mail: &Outgoing) -> Result<Sent, MailError> {
        self.0.lock().push(mail.clone());
        Ok(Sent {
            recipients: vec![mail.to.clone()],
        })
    }
}

/// An outbox whose server never answers.
struct HeldOutbox;

#[async_trait]
impl Outbox for HeldOutbox {
    async fn send(&self, _: &Outgoing) -> Result<Sent, MailError> {
        std::future::pending().await
    }
}

fn server(outbox: Option<Arc<dyn Outbox>>) -> MailServer {
    MailServer::with_mailbox(Arc::new(mailbox()), outbox)
}

fn deadline() -> Deadline {
    Deadline::new(CancellationToken::new())
}

fn send(subject: &str) -> SendArgs {
    SendArgs {
        to: "paul@example.org".to_owned(),
        cc: String::new(),
        subject: subject.to_owned(),
        body: "Bonjour".to_owned(),
        reply: None,
    }
}

fn reply_to(uid: u32) -> ReplyArg {
    ReplyArg {
        folder: "INBOX".to_owned(),
        uid,
    }
}

#[tokio::test]
async fn a_listing_is_newest_first_and_bounded() {
    let server = server(None);
    let list = |limit| ListArgs {
        folder: "INBOX".to_owned(),
        limit,
        unread: false,
    };
    let text = server.list(&deadline(), list(Some(2))).await.unwrap();
    assert!(text.starts_with("2 mails in INBOX"), "{text}");
    assert!(
        text.find("uid 4").unwrap() < text.find("uid 2").unwrap(),
        "{text}"
    );
    for limit in [0, 51] {
        let refused = server.list(&deadline(), list(Some(limit))).await;
        assert!(matches!(refused, Err(MailError::Invalid(_))), "{refused:?}");
    }
}

#[tokio::test]
async fn a_thread_gathers_the_replies_and_the_sent_ones_oldest_first() {
    let text = server(None)
        .thread(
            &deadline(),
            ThreadArgs {
                folder: "INBOX".into(),
                uid: 4,
            },
        )
        .await
        .unwrap();
    assert!(text.starts_with("Thread « Réunion »: 3 mails"), "{text}");
    let first = text.find("text of Réunion").unwrap();
    let sent = text.find("Envoyés uid 9").unwrap();
    let last = text.find("INBOX uid 4").unwrap();
    assert!(first < sent && sent < last, "{text}");
}

#[test]
fn a_long_thread_keeps_every_mail_and_cuts_the_long_texts() {
    let mails: Vec<Mail> = (1..=4)
        .map(|uid| Mail {
            text: Some("é".repeat(THREAD_TEXT_BYTES / 4)),
            cc: "lea@example.org".to_owned(),
            ..mail("INBOX", uid, "a@x", "a@x", "Devis", i64::from(uid))
        })
        .collect();
    let text = write_thread(&mails);
    assert!(text.len() <= THREAD_TEXT_BYTES, "{}", text.len());
    for uid in 1..=4 {
        assert!(text.contains(&format!("INBOX uid {uid} ")), "uid {uid}");
    }
    assert!(text.contains("Cc: lea@example.org"));
    assert_eq!(text.matches("[cut]").count(), 4);
}

#[test]
fn huge_recipient_lines_leave_the_texts_and_every_mail() {
    let mails: Vec<Mail> = (1..=20)
        .map(|uid| Mail {
            from: "paul@example.org, ".repeat(1_000),
            subject: "Devis ".repeat(1_000),
            to: "paul@example.org, ".repeat(1_000),
            cc: "lea@example.org, ".repeat(1_000),
            reply_to: "équipe@example.org, ".repeat(1_000),
            ..mail("INBOX", uid, "a@x", "a@x", "Devis", i64::from(uid))
        })
        .collect();
    let text = write_thread(&mails);
    assert!(text.len() <= THREAD_TEXT_BYTES, "{}", text.len());
    assert_eq!(text.matches("text of Devis").count(), 20);
    // Every line is bounded, and cut between two addresses, never inside one.
    assert!(text.lines().all(|line| line.len() < 1_500), "{text}");
    for whole in [
        "Cc: lea@example.org, ",
        "lea@example.org [cut]",
        "équipe@example.org [cut]",
        "paul@example.org [cut]",
    ] {
        assert!(text.contains(whole), "{whole}");
    }
}

#[test]
fn a_text_is_never_cut_inside_an_address() {
    assert_eq!(cut_text("write to jean@acme.com today", 21), "write to");
    assert_eq!(cut_text("write to Jean today", 11), "write to Je");
}

#[tokio::test]
async fn a_mail_sent_as_an_answer_goes_in_its_thread() {
    let outbox = FakeOutbox::default();
    let text = server(Some(Arc::new(outbox.clone())))
        .send(
            &deadline(),
            SendArgs {
                reply: Some(reply_to(4)),
                ..send("Re: Réunion")
            },
        )
        .await
        .unwrap();
    assert!(text.contains("sent to paul@example.org"), "{text}");
    let sent = outbox.0.lock();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].in_reply_to.as_deref(), Some("re2@x"));
    assert_eq!(sent[0].references, ["re2@x"]);
}

#[tokio::test]
async fn without_an_smtp_server_or_with_a_bad_mail_nothing_is_sent() {
    let error = server(None)
        .send(&deadline(), send("Devis"))
        .await
        .unwrap_err();
    assert!(matches!(error, MailError::NoSender), "{error:?}");

    let outbox = FakeOutbox::default();
    let server = server(Some(Arc::new(outbox.clone())));
    let error = server
        .send(&deadline(), send("Devis\r\nBcc: tous@example.org"))
        .await
        .unwrap_err();
    assert!(matches!(error, MailError::Invalid(_)), "{error:?}");
    let error = server
        .send(
            &deadline(),
            SendArgs {
                reply: Some(reply_to(99)),
                ..send("Devis")
            },
        )
        .await
        .unwrap_err();
    assert!(error.to_string().contains("uid 99"), "{error}");
    assert_eq!(outbox.0.lock().len(), 0);
}

#[tokio::test]
async fn a_call_out_of_time_while_sending_says_the_mail_may_have_left() {
    let error = server(Some(Arc::new(HeldOutbox)))
        .send(&Deadline::within(Duration::from_millis(50)), send("Devis"))
        .await
        .unwrap_err();
    assert!(matches!(error, MailError::MaybeSent), "{error:?}");
}

#[test]
fn the_tools_served_are_the_enum_s() {
    let served: Vec<String> = tools::list().iter().map(|t| t.name.to_string()).collect();
    let named: Vec<&str> = MailTool::ALL.iter().map(MailTool::name).collect();
    assert_eq!(served, named);
}
