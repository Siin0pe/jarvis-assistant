//! The tools on a simulated mailbox and outbox: a sort and its undo, the
//! checks that move nothing, a thread, the rules kept on disk, and a draft
//! from a template sent as an answer.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use super::args::{
    DraftArgs, MoveArg, NoArgs, ReplyArg, RuleAddArgs, SendArgs, SortArgs, TemplateAddArgs,
    ThreadArgs, UndoArgs,
};
use super::{Deadline, MailServer, tools};
use crate::book::Book;
use crate::error::MailError;
use crate::mailbox::{Folder, Mail, Mailbox, Role, Session};
use crate::names::MailTool;
use crate::outbox::{Outbox, Outgoing, Sent};

#[derive(Default)]
struct Boxes {
    folders: BTreeMap<String, (Option<Role>, Vec<Mail>)>,
}

#[derive(Clone, Default)]
struct FakeMailbox(Arc<Mutex<Boxes>>);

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
            .lock()
            .folders
            .iter()
            .map(|(name, (role, _))| Folder {
                name: name.clone(),
                role: *role,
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
        let boxes = self.0.lock();
        let mut mails: Vec<Mail> = boxes.folders[folder]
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
        let boxes = self.0.lock();
        Ok(boxes.folders[folder]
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
        let boxes = self.0.lock();
        Ok(boxes.folders[folder]
            .1
            .iter()
            .filter(|m| m.root.as_deref() == Some(root))
            .map(|m| m.uid)
            .collect())
    }

    async fn find(&mut self, folder: &str, message_id: &str) -> Result<Option<u32>, MailError> {
        let boxes = self.0.lock();
        Ok(boxes.folders[folder]
            .1
            .iter()
            .filter(|m| m.message_id.as_deref() == Some(message_id))
            .map(|m| m.uid)
            .min())
    }

    async fn move_mails(&mut self, folder: &str, uids: &[u32], to: &str) -> Result<(), MailError> {
        let mut boxes = self.0.lock();
        let source = &mut boxes.folders.get_mut(folder).unwrap().1;
        let (moved, kept): (Vec<Mail>, Vec<Mail>) =
            source.drain(..).partition(|m| uids.contains(&m.uid));
        *source = kept;
        let target = &mut boxes.folders.get_mut(to).unwrap().1;
        let first = target.iter().map(|m| m.uid).max().unwrap_or(0) + 100;
        for (uid, mut mail) in (first..).zip(moved) {
            mail.uid = uid;
            mail.folder = to.to_owned();
            target.push(mail);
        }
        Ok(())
    }

    async fn close(self: Box<Self>) {}
}

fn mail(folder: &str, uid: u32, id: Option<&str>, root: &str, subject: &str, at: i64) -> Mail {
    Mail {
        folder: folder.to_owned(),
        uid,
        seen: false,
        from: "Paul <paul@example.org>".to_owned(),
        to: "ana@example.org".to_owned(),
        date: format!("t{at}"),
        timestamp: Some(at),
        subject: subject.to_owned(),
        message_id: id.map(str::to_owned),
        root: Some(root.to_owned()),
        text: Some(format!("text of {subject}")),
        ..Mail::default()
    }
}

fn mailbox() -> FakeMailbox {
    let fake = FakeMailbox::default();
    {
        let mut boxes = fake.0.lock();
        boxes.folders.insert(
            "INBOX".to_owned(),
            (
                None,
                vec![
                    mail("INBOX", 1, Some("root@x"), "root@x", "Réunion", 10),
                    mail("INBOX", 2, Some("bill@x"), "bill@x", "Facture EDF", 20),
                    mail("INBOX", 3, None, "lost@x", "Sans identifiant", 30),
                    mail("INBOX", 4, Some("re2@x"), "root@x", "Re: Réunion", 50),
                ],
            ),
        );
        boxes.folders.insert(
            "Envoyés".to_owned(),
            (
                Some(Role::Sent),
                vec![mail(
                    "Envoyés",
                    9,
                    Some("re1@x"),
                    "root@x",
                    "Re: Réunion",
                    40,
                )],
            ),
        );
        boxes
            .folders
            .insert("Factures".to_owned(), (None, Vec::new()));
        boxes
            .folders
            .insert("Corbeille".to_owned(), (None, Vec::new()));
    }
    fake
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

fn server(fake: &FakeMailbox) -> (MailServer, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let server =
        MailServer::with_mailbox(folder.path().to_path_buf(), Arc::new(fake.clone()), None)
            .unwrap();
    (server, folder)
}

fn server_sending(fake: &FakeMailbox, outbox: &FakeOutbox) -> (MailServer, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let server = MailServer::with_mailbox(
        folder.path().to_path_buf(),
        Arc::new(fake.clone()),
        Some(Arc::new(outbox.clone())),
    )
    .unwrap();
    (server, folder)
}

fn deadline() -> Deadline {
    Deadline::new(CancellationToken::new())
}

fn one_move(uid: u32, to: &str) -> SortArgs {
    SortArgs {
        moves: vec![MoveArg {
            folder: "INBOX".to_owned(),
            uid,
            to: to.to_owned(),
        }],
    }
}

fn subjects(fake: &FakeMailbox, folder: &str) -> Vec<String> {
    fake.0.lock().folders[folder]
        .1
        .iter()
        .map(|m| m.subject.clone())
        .collect()
}

#[tokio::test]
async fn a_sort_is_recorded_and_its_undo_puts_the_mails_back() {
    let fake = mailbox();
    let (server, folder) = server(&fake);
    let sorted = server
        .sort(&deadline(), one_move(2, "Factures"))
        .await
        .unwrap();
    assert!(sorted.contains("1 mails moved"), "{sorted}");
    assert_eq!(subjects(&fake, "Factures"), ["Facture EDF"]);
    let stored = Book::load(folder.path()).unwrap();
    assert_eq!(stored.sorts.len(), 1);
    assert_eq!(stored.sorts[0].moves[0].message_id, "bill@x");

    let undone = server
        .undo(&deadline(), UndoArgs { sort: None })
        .await
        .unwrap();
    assert!(undone.contains("Put back 1 mails"), "{undone}");
    assert_eq!(subjects(&fake, "Factures"), Vec::<String>::new());
    assert!(subjects(&fake, "INBOX").contains(&"Facture EDF".to_owned()));
    assert_eq!(Book::load(folder.path()).unwrap().sorts, []);
    let again = server.undo(&deadline(), UndoArgs { sort: None }).await;
    assert!(matches!(again, Err(MailError::Invalid(_))), "{again:?}");
}

#[tokio::test]
async fn a_trash_destination_an_unknown_mail_or_a_mail_without_id_moves_nothing() {
    let fake = mailbox();
    let (server, folder) = server(&fake);
    for args in [
        one_move(2, "Corbeille"),
        one_move(2, "Nulle part"),
        SortArgs {
            moves: vec![
                MoveArg {
                    folder: "INBOX".into(),
                    uid: 2,
                    to: "Factures".into(),
                },
                MoveArg {
                    folder: "INBOX".into(),
                    uid: 77,
                    to: "Factures".into(),
                },
            ],
        },
        one_move(3, "Factures"),
    ] {
        let refused = server.sort(&deadline(), args).await;
        assert!(matches!(refused, Err(MailError::Invalid(_))), "{refused:?}");
    }
    assert_eq!(subjects(&fake, "INBOX").len(), 4);
    assert_eq!(subjects(&fake, "Factures"), Vec::<String>::new());
    assert_eq!(Book::load(folder.path()).unwrap().sorts, []);
}

#[tokio::test]
async fn an_undo_leaves_a_mail_moved_elsewhere_meanwhile() {
    let fake = mailbox();
    let (server, _folder) = server(&fake);
    server
        .sort(&deadline(), one_move(2, "Factures"))
        .await
        .unwrap();
    // The user moves it on by hand.
    let uid = fake.0.lock().folders["Factures"].1[0].uid;
    let mut session = fake.clone();
    session
        .move_mails("Factures", &[uid], "Corbeille")
        .await
        .unwrap();
    let undone = server
        .undo(&deadline(), UndoArgs { sort: None })
        .await
        .unwrap();
    assert!(undone.contains("Put back 0 mails"), "{undone}");
    assert!(
        undone.contains("« Facture EDF » is no longer in Factures"),
        "{undone}"
    );
    assert_eq!(subjects(&fake, "Corbeille"), ["Facture EDF"]);
}

#[tokio::test]
async fn a_thread_gathers_the_replies_and_the_sent_ones_oldest_first() {
    let fake = mailbox();
    let (server, _folder) = server(&fake);
    let text = server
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

#[tokio::test]
async fn without_an_account_the_mailbox_tools_say_what_to_set_and_rules_still_work() {
    let folder = tempfile::tempdir().unwrap();
    let server = MailServer::open(folder.path(), Ok(None)).unwrap();
    let listed = server.folders(&deadline(), NoArgs {}).await;
    assert!(matches!(listed, Err(MailError::NoAccount)), "{listed:?}");
    let added = server
        .rule_add(RuleAddArgs {
            text: "Les factures d'EDF vont dans Factures".into(),
        })
        .await
        .unwrap();
    assert!(added.contains("Les factures d'EDF"), "{added}");
    let rules = server.rules(NoArgs {}).await.unwrap();
    assert!(
        rules.contains("Les factures d'EDF vont dans Factures"),
        "{rules}"
    );
    assert_eq!(Book::load(folder.path()).unwrap().rules.len(), 1);
}

#[test]
fn the_tools_served_are_the_enum_s() {
    let served: Vec<String> = tools::list().iter().map(|t| t.name.to_string()).collect();
    let named: Vec<&str> = MailTool::ALL.iter().map(MailTool::name).collect();
    assert_eq!(served, named);
}

fn reply_to(uid: u32) -> ReplyArg {
    ReplyArg {
        folder: "INBOX".to_owned(),
        uid,
    }
}

#[tokio::test]
async fn a_draft_from_a_template_answers_a_mail_and_sends_nothing() {
    let fake = mailbox();
    let outbox = FakeOutbox::default();
    let (server, _folder) = server_sending(&fake, &outbox);
    let added = server
        .template_add(TemplateAddArgs {
            name: "Facture reçue".to_owned(),
            subject: "Facture {mois}".to_owned(),
            body: "Bonjour {prénom},\nbien reçu la facture de {mois}.".to_owned(),
        })
        .await
        .unwrap();
    let id = added
        .split("id ")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
        .unwrap()
        .to_owned();
    let draft = |fields: &[(&str, &str)]| DraftArgs {
        to: None,
        cc: None,
        subject: None,
        body: None,
        reply: Some(reply_to(2)),
        template: Some(id.clone()),
        fields: fields
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
    };
    let missing = server
        .draft(&deadline(), draft(&[("prénom", "Paul")]))
        .await
        .unwrap_err();
    assert!(missing.to_string().contains("mois"), "{missing}");
    let text = server
        .draft(
            &deadline(),
            draft(&[("prénom", "Paul"), ("mois", "novembre")]),
        )
        .await
        .unwrap();
    assert!(text.contains("To: Paul <paul@example.org>"), "{text}");
    // An answer keeps the answered mail's subject.
    assert!(text.contains("Subject: Re: Facture EDF"), "{text}");
    assert!(
        text.contains("Bonjour Paul,\nbien reçu la facture de novembre."),
        "{text}"
    );
    assert!(text.contains("mail.send"), "{text}");
    assert_eq!(outbox.0.lock().len(), 0, "a draft sends nothing");
}

#[tokio::test]
async fn a_mail_sent_as_an_answer_goes_in_its_thread() {
    let fake = mailbox();
    let outbox = FakeOutbox::default();
    let (server, _folder) = server_sending(&fake, &outbox);
    let text = server
        .send(
            &deadline(),
            SendArgs {
                to: "Paul <paul@example.org>".to_owned(),
                cc: String::new(),
                subject: "Re: Réunion".to_owned(),
                body: "D'accord pour jeudi.".to_owned(),
                reply: Some(reply_to(4)),
            },
        )
        .await
        .unwrap();
    assert!(text.contains("sent to Paul <paul@example.org>"), "{text}");
    let sent = outbox.0.lock();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].in_reply_to.as_deref(), Some("re2@x"));
    assert_eq!(sent[0].references, ["re2@x"]);
    assert_eq!(sent[0].body, "D'accord pour jeudi.");
}

#[tokio::test]
async fn without_an_smtp_server_or_with_a_bad_mail_nothing_is_sent() {
    let fake = mailbox();
    let (server, _folder) = server(&fake);
    let send = |subject: &str| SendArgs {
        to: "paul@example.org".to_owned(),
        cc: String::new(),
        subject: subject.to_owned(),
        body: "Bonjour".to_owned(),
        reply: None,
    };
    let error = server.send(&deadline(), send("Devis")).await.unwrap_err();
    assert!(matches!(error, MailError::NoSender), "{error:?}");

    let outbox = FakeOutbox::default();
    let (server, _folder) = server_sending(&fake, &outbox);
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
