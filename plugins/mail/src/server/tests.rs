//! The tools on a simulated mailbox and outbox: a listing, a thread, a mail
//! sent as an answer, and what sends nothing.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use parking_lot::Mutex;
use serde_json::json;
use tokio_util::sync::CancellationToken;

use super::args::{ListArgs, ReplyArg, SendArgs, ThreadArgs};
use super::read::{THREAD_TEXT_BYTES, Thread, cut_text, write_thread};
use super::{Access, Deadline, MailServer, Sending, tools};
use crate::account::Account;
use crate::discovery::ServerDirectory;
use crate::error::{MailError, Proposal, ProposedSecurity, ProposedServer};
use crate::mailbox::{Attachment, Folder, Mail, Mailbox, Session};
use crate::names::MailTool;
use crate::outbox::{Outbox, Outgoing, Person, Sent};

/// One folder of [`FakeMailbox`].
#[derive(Clone)]
struct FakeFolder {
    sent: bool,
    selectable: bool,
    mails: Vec<Mail>,
}

/// Folders by name: whether each holds the sent mails, whether it can be
/// opened, and its mails.
#[derive(Clone)]
struct FakeMailbox(Arc<BTreeMap<String, FakeFolder>>);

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
            .map(|(name, folder)| Folder {
                name: name.clone(),
                sent: folder.sent,
                selectable: folder.selectable,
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
            .mails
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
            .mails
            .iter()
            .filter(|m| uids.contains(&m.uid))
            .map(|m| Mail {
                text: if with_text { m.text.clone() } else { None },
                attachments: if with_text {
                    m.attachments.clone()
                } else {
                    Vec::new()
                },
                cut: with_text && m.cut,
                ..m.clone()
            })
            .collect())
    }

    async fn thread(&mut self, folder: &str, root: &str) -> Result<Vec<u32>, MailError> {
        Ok(self.0[folder]
            .mails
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
            FakeFolder {
                sent: false,
                selectable: true,
                mails: vec![
                    mail("INBOX", 1, "root@x", "root@x", "Réunion", 10),
                    mail("INBOX", 2, "bill@x", "bill@x", "Facture EDF", 20),
                    mail("INBOX", 4, "re2@x", "root@x", "Re: Réunion", 50),
                ],
            },
        ),
        (
            "Envoyés".to_owned(),
            FakeFolder {
                sent: true,
                selectable: true,
                mails: vec![mail("Envoyés", 9, "re1@x", "root@x", "Re: Réunion", 40)],
            },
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
            recipients: mail
                .to
                .iter()
                .chain(&mail.cc)
                .map(|person| person.email.clone())
                .collect(),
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

/// Records the domain each discovery asked for and answers what it was given.
struct FakeDirectory {
    domain: Mutex<Option<String>>,
    calls: Mutex<usize>,
    answer: Option<Proposal>,
}

#[async_trait]
impl ServerDirectory for FakeDirectory {
    async fn servers(&self, domain: &str) -> Option<Proposal> {
        *self.domain.lock() = Some(domain.to_owned());
        *self.calls.lock() += 1;
        self.answer.clone()
    }
}

fn account_of(pairs: &[(&str, &str)]) -> Result<Option<Account>, MailError> {
    let map: BTreeMap<String, String> = pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    Account::from_settings(move |key| map.get(key).cloned())
}

fn proposal() -> Proposal {
    Proposal {
        imap: Some(ProposedServer {
            host: "imap.example.org".into(),
            port: 993,
            security: ProposedSecurity::Tls,
        }),
        smtp: Some(ProposedServer {
            host: "smtp.example.org".into(),
            port: 587,
            security: ProposedSecurity::StartTls,
        }),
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
        to: vec![Person {
            name: None,
            email: "paul@example.org".to_owned(),
        }],
        cc: Vec::new(),
        subject: subject.to_owned(),
        body: "Bonjour".to_owned(),
        reply: None,
    }
}

#[test]
fn send_args_lists_recipients_and_copies_as_people() {
    let args: SendArgs = serde_json::from_value(json!({
        "to": [
            { "email": "paul@example.org" },
            { "name": "Léa", "email": "lea@example.org" }
        ],
        "cc": [{ "name": "Ana", "email": "ana@example.org" }],
        "subject": "Devis",
        "body": "Bonjour"
    }))
    .unwrap();
    assert_eq!(
        args.to,
        [
            Person {
                name: None,
                email: "paul@example.org".to_owned(),
            },
            Person {
                name: Some("Léa".to_owned()),
                email: "lea@example.org".to_owned(),
            },
        ]
    );
    assert_eq!(
        args.cc,
        [Person {
            name: Some("Ana".to_owned()),
            email: "ana@example.org".to_owned(),
        }]
    );
    assert!(
        serde_json::from_value::<SendArgs>(json!({
            "to": "paul@example.org",
            "subject": "Devis",
            "body": "Bonjour"
        }))
        .is_err()
    );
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
    assert!(!text.contains("Sent mails were not read"), "{text}");
    let first = text.find("text of Réunion").unwrap();
    let sent = text.find("Envoyés uid 9").unwrap();
    let last = text.find("INBOX uid 4").unwrap();
    assert!(first < sent && sent < last, "{text}");
}

#[tokio::test]
async fn a_thread_says_when_no_readable_sent_folder_exists_unless_reading_sent() {
    let without_sent = FakeMailbox(Arc::new(BTreeMap::from([(
        "INBOX".to_owned(),
        FakeFolder {
            sent: false,
            selectable: true,
            mails: vec![mail("INBOX", 1, "root@x", "root@x", "Réunion", 10)],
        },
    )])));
    let text = MailServer::with_mailbox(Arc::new(without_sent), None)
        .thread(
            &deadline(),
            ThreadArgs {
                folder: "INBOX".into(),
                uid: 1,
            },
        )
        .await
        .unwrap();
    assert!(
        text.contains("Sent mails were not read: this server marks no readable sent folder."),
        "{text}"
    );

    let unselectable_sent = FakeMailbox(Arc::new(BTreeMap::from([
        (
            "INBOX".to_owned(),
            FakeFolder {
                sent: false,
                selectable: true,
                mails: vec![mail("INBOX", 1, "root@x", "root@x", "Réunion", 10)],
            },
        ),
        (
            "Envoyés".to_owned(),
            FakeFolder {
                sent: true,
                selectable: false,
                mails: Vec::new(),
            },
        ),
    ])));
    let text = MailServer::with_mailbox(Arc::new(unselectable_sent), None)
        .thread(
            &deadline(),
            ThreadArgs {
                folder: "INBOX".into(),
                uid: 1,
            },
        )
        .await
        .unwrap();
    assert!(text.contains("Sent mails were not read"), "{text}");

    // Reading the sent folder itself does not claim sent mails were skipped.
    let from_sent = server(None)
        .thread(
            &deadline(),
            ThreadArgs {
                folder: "Envoyés".into(),
                uid: 9,
            },
        )
        .await
        .unwrap();
    assert!(
        !from_sent.contains("Sent mails were not read"),
        "{from_sent}"
    );
}

#[test]
fn attachments_and_cut_mails_are_written_in_a_thread() {
    let mails = vec![
        Mail {
            attachments: vec![
                Attachment {
                    name: Some("facture.pdf".to_owned()),
                    bytes: 1_536,
                    cut: false,
                },
                Attachment {
                    name: None,
                    bytes: 512,
                    cut: false,
                },
            ],
            ..mail("INBOX", 1, "a@x", "a@x", "Devis", 1)
        },
        Mail {
            attachments: vec![
                Attachment {
                    name: Some("plan.png".to_owned()),
                    bytes: 2_048,
                    cut: false,
                },
                Attachment {
                    name: Some("annexe.pdf".to_owned()),
                    bytes: 196_608,
                    cut: true,
                },
            ],
            cut: true,
            ..mail("INBOX", 2, "b@x", "a@x", "Re: Devis", 2)
        },
        Mail {
            cut: true,
            ..mail("INBOX", 3, "c@x", "a@x", "Re: Devis", 3)
        },
        mail("INBOX", 4, "d@x", "a@x", "Re: Devis", 4),
    ];
    let text = write_thread(&Thread {
        mails,
        sent_missing: false,
    });
    assert!(
        text.contains("Attachments: facture.pdf (1.5 KiB), unnamed (512 B)"),
        "{text}"
    );
    assert!(
        text.contains(
            "Attachments: plan.png (2.0 KiB), annexe.pdf (at least 192.0 KiB); mail cut, more attachments may follow"
        ),
        "{text}"
    );
    assert!(
        text.contains("Attachments: mail cut, attachments may follow"),
        "{text}"
    );
    assert_eq!(text.matches("Attachments:").count(), 3, "{text}");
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
    let text = write_thread(&Thread {
        mails,
        sent_missing: false,
    });
    assert!(text.len() <= THREAD_TEXT_BYTES, "{}", text.len());
    for uid in 1..=4 {
        assert!(text.contains(&format!("INBOX uid {uid} ")), "uid {uid}");
    }
    assert!(text.contains("Cc: lea@example.org"));
    assert_eq!(text.matches("[cut]").count(), 4);
}

#[test]
fn huge_recipient_lines_leave_the_texts_and_every_mail() {
    let attachments: Vec<Attachment> = (0..100)
        .map(|_| Attachment {
            name: Some("piece.pdf".to_owned()),
            bytes: 1_024,
            cut: false,
        })
        .collect();
    let mails: Vec<Mail> = (1..=20)
        .map(|uid| Mail {
            from: "paul@example.org, ".repeat(1_000),
            subject: "Devis ".repeat(1_000),
            to: "paul@example.org, ".repeat(1_000),
            cc: "lea@example.org, ".repeat(1_000),
            reply_to: "équipe@example.org, ".repeat(1_000),
            attachments: attachments.clone(),
            ..mail("INBOX", uid, "a@x", "a@x", "Devis", i64::from(uid))
        })
        .collect();
    let text = write_thread(&Thread {
        mails,
        sent_missing: true,
    });
    assert!(text.len() <= THREAD_TEXT_BYTES, "{}", text.len());
    assert!(text.contains("Sent mails were not read"), "{text}");
    assert_eq!(text.matches("text of Devis").count(), 20);
    // Every line is bounded, and cut between two items, never inside one.
    assert!(text.lines().all(|line| line.len() < 1_500), "{text}");
    for whole in [
        "Cc: lea@example.org, ",
        "lea@example.org [cut]",
        "équipe@example.org [cut]",
        "paul@example.org [cut]",
        "Attachments: piece.pdf (1.0 KiB), ",
        "piece.pdf (1.0 KiB) [cut]",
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
    assert!(matches!(error, MailError::NoSender { .. }), "{error:?}");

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

#[tokio::test]
async fn a_missing_server_proposes_what_autoconfig_found_without_opening_a_session() {
    let directory = Arc::new(FakeDirectory {
        domain: Mutex::new(None),
        calls: Mutex::new(0),
        answer: Some(proposal()),
    });
    let account = account_of(&[
        ("JARVIS_SETTING_ADDRESS", "ana@example.org"),
        ("JARVIS_SETTING_PASSWORD", "x"),
    ])
    .unwrap();
    let server = MailServer::with_directory(Ok(account), directory.clone());
    let error = server
        .list(
            &deadline(),
            ListArgs {
                folder: "INBOX".into(),
                limit: None,
                unread: false,
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(error, MailError::NoServer { .. }), "{error:?}");
    let text = error.to_string();
    assert!(text.contains("imap.example.org:993 (TLS)"), "{text}");
    assert!(text.contains("smtp.example.org:587 (STARTTLS)"), "{text}");
    assert_eq!(directory.domain.lock().as_deref(), Some("example.org"));
    assert_eq!(*directory.calls.lock(), 1);

    let no_smtp = account_of(&[
        ("JARVIS_SETTING_ADDRESS", "ana@example.org"),
        ("JARVIS_SETTING_PASSWORD", "x"),
        ("JARVIS_SETTING_HOST", "imap.example.org"),
    ])
    .unwrap();
    let server = MailServer::with_directory(Ok(no_smtp), directory.clone());
    let error = server.send(&deadline(), send("Devis")).await.unwrap_err();
    assert!(
        matches!(&error, MailError::NoSender { proposed } if proposed.is_empty()),
        "{error:?}"
    );
    assert_eq!(*directory.calls.lock(), 1);
}

#[tokio::test]
async fn nothing_usable_keeps_the_message_asking_for_the_servers() {
    let directory = Arc::new(FakeDirectory {
        domain: Mutex::new(None),
        calls: Mutex::new(0),
        answer: None,
    });
    let account = account_of(&[
        ("JARVIS_SETTING_ADDRESS", "ana@example.org"),
        ("JARVIS_SETTING_PASSWORD", "x"),
    ])
    .unwrap();
    let server = MailServer::with_directory(Ok(account), directory.clone());
    let error = server
        .list(
            &deadline(),
            ListArgs {
                folder: "INBOX".into(),
                limit: None,
                unread: false,
            },
        )
        .await
        .unwrap_err();
    let text = error.to_string();
    assert!(
        text.contains(
            "the server of this address's provider is not known: the user enters the IMAP server, and the SMTP server to send"
        ),
        "{text}"
    );
    assert!(!text.contains("autoconfig"), "{text}");
    assert_eq!(directory.domain.lock().as_deref(), Some("example.org"));

    let error = server.send(&deadline(), send("Devis")).await.unwrap_err();
    let text = error.to_string();
    assert!(matches!(error, MailError::NoSender { .. }), "{error:?}");
    assert!(text.contains("no SMTP server is set"), "{text}");
    assert!(!text.contains("autoconfig"), "{text}");
    assert_eq!(*directory.calls.lock(), 2);
}

#[tokio::test]
async fn a_typed_host_never_asks_the_database() {
    let directory = Arc::new(FakeDirectory {
        domain: Mutex::new(None),
        calls: Mutex::new(0),
        answer: Some(proposal()),
    });
    let server = MailServer::with_access(
        Access::Ready(Arc::new(mailbox())),
        Sending::NotSet,
        directory.clone(),
        None,
    );
    let text = server
        .list(
            &deadline(),
            ListArgs {
                folder: "INBOX".into(),
                limit: None,
                unread: false,
            },
        )
        .await
        .unwrap();
    assert!(text.contains("3 mails in INBOX"), "{text}");
    let error = server.send(&deadline(), send("Devis")).await.unwrap_err();
    assert!(matches!(error, MailError::NoSender { .. }), "{error:?}");
    assert_eq!(*directory.calls.lock(), 0);
    assert_eq!(*directory.domain.lock(), None);
}
