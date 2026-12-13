//! The IMAP adapter against a scripted server: login, folders, listing
//! without marking read, a thread, and a move that never deletes.

use std::sync::Arc;

use parking_lot::Mutex;

use super::ImapSession;
use crate::account::Account;
use crate::error::MailError;
use crate::mailbox::{Role, Session};

mod fake;

use fake::{Fake, FakeMail, State, raw};

fn account(password: &str) -> Account {
    Account::from_settings(|key| match key {
        "JARVIS_SETTING_HOST" => Some("imap.example".to_owned()),
        "JARVIS_SETTING_USERNAME" => Some("ana".to_owned()),
        "JARVIS_SETTING_PASSWORD" => Some(password.to_owned()),
        _ => None,
    })
    .unwrap()
    .unwrap()
}

fn state() -> Arc<Mutex<State>> {
    let mut state = State::default();
    state.folders.insert(
        "INBOX".to_owned(),
        (
            String::new(),
            vec![
                FakeMail {
                    uid: 3,
                    seen: true,
                    raw: raw(
                        "Paul <paul@example.org>",
                        "Réunion",
                        "root@x",
                        None,
                        "Jeudi ?",
                    ),
                },
                FakeMail {
                    uid: 5,
                    seen: false,
                    raw: raw(
                        "Ana <ana@example.org>",
                        "Re: Réunion",
                        "reply@x",
                        Some("root@x"),
                        "Oui.",
                    ),
                },
                FakeMail {
                    uid: 8,
                    seen: false,
                    raw: raw(
                        "EDF <facture@edf.example>",
                        "Votre facture",
                        "bill@x",
                        None,
                        "42 €",
                    ),
                },
            ],
        ),
    );
    state
        .folders
        .insert("Factures".to_owned(), (String::new(), Vec::new()));
    state
        .folders
        .insert("Re&AOc-us".to_owned(), (String::new(), Vec::new()));
    state
        .folders
        .insert("Trash".to_owned(), ("\\Trash".to_owned(), Vec::new()));
    Arc::new(Mutex::new(state))
}

/// A session logged in to a fake with these capabilities.
async fn session(
    capabilities: &'static str,
    password: &str,
) -> (
    Result<ImapSession<tokio::io::DuplexStream>, MailError>,
    Arc<Mutex<State>>,
) {
    let shared = state();
    let (client, server) = tokio::io::duplex(1 << 20);
    let fake = Fake {
        capabilities,
        user: "ana",
        password: "s3cret",
        state: Arc::clone(&shared),
    };
    tokio::spawn(fake.serve(server));
    (ImapSession::login(client, &account(password)).await, shared)
}

#[tokio::test]
async fn a_login_with_plain_lists_the_folders_with_their_roles() {
    let (session, state) = session("AUTH=PLAIN MOVE", "s3cret").await;
    let mut session = session.unwrap();
    let folders = session.folders().await.unwrap();
    let names: Vec<&str> = folders.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Factures", "INBOX", "Reçus", "Trash"]);
    assert_eq!(folders[3].role, Some(Role::Trash));
    assert!(folders[3].purges());
    assert!(!folders[0].purges());
    // The password went in the SASL answer, never in a logged command.
    let log = state.lock().log.join("\n");
    assert!(log.contains("AUTHENTICATE PLAIN"), "{log}");
    assert!(!log.contains("s3cret"), "{log}");
}

#[tokio::test]
async fn a_wrong_password_is_a_login_error_with_plain_and_with_login() {
    let (plain, _) = session("AUTH=PLAIN", "wrong").await;
    assert!(matches!(plain, Err(MailError::Login)), "{:?}", plain.err());
    let (login, _) = session("", "wrong").await;
    assert!(matches!(login, Err(MailError::Login)), "{:?}", login.err());
    let (login, _) = session("", "s3cret").await;
    assert!(login.is_ok());
}

#[tokio::test]
async fn a_listing_is_newest_first_and_marks_nothing_read() {
    let (session, state) = session("AUTH=PLAIN", "s3cret").await;
    let mut session = session.unwrap();
    let mails = session.recent("INBOX", 2, false).await.unwrap();
    let uids: Vec<u32> = mails.iter().map(|m| m.uid).collect();
    assert_eq!(uids, [8, 5]);
    assert_eq!(mails[0].subject, "Votre facture");
    assert_eq!(mails[0].from, "EDF <facture@edf.example>");
    assert!(!mails[0].seen);
    let unread = session.recent("INBOX", 10, true).await.unwrap();
    assert_eq!(unread.iter().map(|m| m.uid).collect::<Vec<_>>(), [8, 5]);
    let read = session.mails("INBOX", &[5], true).await.unwrap();
    assert_eq!(read[0].text.as_deref().map(str::trim), Some("Oui."));
    // Every read was a PEEK: the unread mails stay unread.
    let inbox = &state.lock().folders["INBOX"].1;
    assert!(inbox.iter().filter(|m| m.uid != 3).all(|m| !m.seen));
}

#[tokio::test]
async fn a_thread_holds_its_first_mail_and_the_replies() {
    let (session, _) = session("AUTH=PLAIN", "s3cret").await;
    let mut session = session.unwrap();
    let reply = session.mails("INBOX", &[5], false).await.unwrap();
    assert_eq!(reply[0].root.as_deref(), Some("root@x"));
    let mut uids = session.thread("INBOX", "root@x").await.unwrap();
    uids.sort_unstable();
    assert_eq!(uids, [3, 5]);
    assert_eq!(session.find("INBOX", "bill@x").await.unwrap(), Some(8));
    assert_eq!(session.find("INBOX", "nothing@x").await.unwrap(), None);
}

#[tokio::test]
async fn a_move_uses_imap_move_and_never_a_deletion() {
    let (session, state) = session("AUTH=PLAIN MOVE", "s3cret").await;
    let mut session = session.unwrap();
    session.move_mails("INBOX", &[8], "Reçus").await.unwrap();
    let id = session.find("Reçus", "bill@x").await.unwrap();
    assert_eq!(id, Some(1));
    Box::new(session).close().await;
    let state = state.lock();
    assert_eq!(state.folders["INBOX"].1.len(), 2);
    assert_eq!(state.folders["Re&AOc-us"].1.len(), 1);
    let log = state.log.join("\n").to_ascii_uppercase();
    assert!(log.contains("UID MOVE 8 \"RE&AOC-US\""), "{log}");
    for refused in ["STORE", "EXPUNGE", "DELETE", "COPY"] {
        assert!(!log.contains(refused), "{refused} in {log}");
    }
}

#[tokio::test]
async fn a_server_without_move_is_refused_and_nothing_moves() {
    let (session, state) = session("AUTH=PLAIN", "s3cret").await;
    let mut session = session.unwrap();
    let moved = session.move_mails("INBOX", &[8], "Factures").await;
    assert!(matches!(moved, Err(MailError::Unsupported(_))), "{moved:?}");
    let state = state.lock();
    assert_eq!(state.folders["INBOX"].1.len(), 3);
    assert!(!state.log.join("\n").contains("MOVE"));
}
