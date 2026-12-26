//! The SMTP side against a local fake server that speaks just enough SMTP
//! (RFC 5321) and logs what it was sent; no real account.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use parking_lot::Mutex;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

use super::*;

/// What the fake server received.
#[derive(Debug, Default)]
struct Log {
    commands: Vec<String>,
    data: String,
}

/// How the fake server answers.
#[derive(Clone, Copy)]
struct Script {
    password: &'static str,
    refuse_recipients: bool,
    /// What happens once the mail is received.
    after_data: AfterData,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AfterData {
    Queued,
    Silent,
    Closed,
}

/// One session of the fake server.
async fn session(stream: TcpStream, script: Script, written: Arc<Mutex<Log>>) {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    write.write_all(b"220 fake ESMTP\r\n").await.unwrap();
    while let Ok(Some(line)) = lines.next_line().await {
        written.lock().commands.push(line.clone());
        let upper = line.to_ascii_uppercase();
        let answer: &[u8] = if upper.starts_with("EHLO") {
            b"250-fake\r\n250-AUTH PLAIN LOGIN\r\n250 8BITMIME\r\n"
        } else if let Some(token) = line.strip_prefix("AUTH PLAIN ") {
            let decoded = STANDARD.decode(token.trim()).unwrap();
            let expected = format!("\0ana@example.org\0{}", script.password);
            if decoded == expected.as_bytes() {
                b"235 2.7.0 ok\r\n"
            } else if decoded.ends_with(b"\0account-password") {
                b"534 5.7.9 application-specific password required\r\n"
            } else {
                b"535 5.7.8 bad credentials marker-server-text\r\n"
            }
        } else if upper.starts_with("MAIL FROM") {
            b"250 ok\r\n"
        } else if upper.starts_with("RCPT TO") {
            if script.refuse_recipients {
                b"550 5.1.1 no such user marker-server-text\r\n"
            } else {
                b"250 ok\r\n"
            }
        } else if upper == "DATA" {
            write.write_all(b"354 go on\r\n").await.unwrap();
            while let Ok(Some(data)) = lines.next_line().await {
                if data == "." {
                    break;
                }
                let mut log = written.lock();
                log.data.push_str(&data);
                log.data.push('\n');
            }
            match script.after_data {
                AfterData::Queued => b"250 queued\r\n",
                AfterData::Closed => break,
                AfterData::Silent => {
                    std::future::pending::<()>().await;
                    break;
                }
            }
        } else if upper == "QUIT" {
            write.write_all(b"221 bye\r\n").await.unwrap();
            break;
        } else {
            b"250 ok\r\n"
        };
        write.write_all(answer).await.unwrap();
    }
}

/// Serves SMTP sessions on a local port; returns the port and the log.
async fn fake(script: Script) -> (u16, Arc<Mutex<Log>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let log = Arc::new(Mutex::new(Log::default()));
    let written = Arc::clone(&log);
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let written = Arc::clone(&written);
            tokio::spawn(session(stream, script, written));
        }
    });
    (port, log)
}

fn outbox(port: u16, password: &str) -> SmtpOutbox {
    let account = Account::from_settings(|key| match key {
        "JARVIS_SETTING_ADDRESS" => Some("ana@example.org".to_owned()),
        "JARVIS_SETTING_HOST" => Some("imap.example.org".to_owned()),
        "JARVIS_SETTING_PASSWORD" => Some(password.to_owned()),
        "JARVIS_SETTING_SMTP_HOST" => Some("127.0.0.1".to_owned()),
        "JARVIS_SETTING_SMTP_PORT" => Some(port.to_string()),
        _ => None,
    })
    .unwrap()
    .unwrap();
    SmtpOutbox::plain(&account).unwrap()
}

fn reply() -> Outgoing {
    Outgoing {
        to: "\"Dupont, Paul\" <paul@example.org>".into(),
        cc: "lea@example.org".into(),
        subject: "Re: Devis n° 42".into(),
        body: "Bonjour Paul,\nC'est d'accord.\n".into(),
        in_reply_to: Some("m1@example.org".into()),
        references: vec!["root@example.org".into(), "m1@example.org".into()],
    }
}

#[tokio::test]
async fn a_mail_goes_to_its_recipients_with_its_reply_headers() {
    let (port, log) = fake(Script {
        password: "s3cret",
        refuse_recipients: false,
        after_data: AfterData::Queued,
    })
    .await;
    let sent = outbox(port, "s3cret").send(&reply()).await.unwrap();
    assert_eq!(sent.recipients, ["paul@example.org", "lea@example.org"]);
    let log = log.lock();
    let commands: Vec<&str> = log
        .commands
        .iter()
        .map(String::as_str)
        .filter(|command| {
            !["EHLO", "AUTH", "NOOP", "QUIT"]
                .iter()
                .any(|prefix| command.starts_with(prefix))
        })
        .collect();
    assert_eq!(
        commands,
        [
            "MAIL FROM:<ana@example.org>",
            "RCPT TO:<paul@example.org>",
            "RCPT TO:<lea@example.org>",
            "DATA",
        ]
    );
    assert!(log.commands.iter().any(|c| c.starts_with("AUTH PLAIN ")));
    for header in [
        "From: ana@example.org",
        "In-Reply-To: <m1@example.org>",
        "References: <root@example.org> <m1@example.org>",
        "Content-Type: text/plain; charset=utf-8",
    ] {
        assert!(log.data.contains(header), "{header} in\n{}", log.data);
    }
    assert!(log.data.contains("Message-ID: <"), "{}", log.data);
    assert!(log.data.contains("@example.org>"), "{}", log.data);
}

#[tokio::test]
async fn a_wrong_password_is_a_login_error_and_sends_nothing() {
    let (port, log) = fake(Script {
        password: "s3cret",
        refuse_recipients: false,
        after_data: AfterData::Queued,
    })
    .await;
    for password in ["wrong", "account-password"] {
        let error = outbox(port, password).send(&reply()).await.unwrap_err();
        assert!(matches!(error, MailError::Login), "{password}: {error:?}");
    }
    assert!(
        !log.lock()
            .commands
            .iter()
            .any(|c| c.starts_with("MAIL FROM")),
        "{:?}",
        log.lock().commands
    );
}

#[tokio::test]
async fn a_refused_recipient_sends_nothing_and_never_quotes_the_server() {
    let (port, log) = fake(Script {
        password: "s3cret",
        refuse_recipients: true,
        after_data: AfterData::Queued,
    })
    .await;
    let error = outbox(port, "s3cret").send(&reply()).await.unwrap_err();
    let text = error.to_string();
    assert!(matches!(error, MailError::NotSent { .. }), "{error:?}");
    assert!(text.contains("code 550"), "{text}");
    assert!(!text.contains("marker-server-text"), "{text}");
    assert!(!log.lock().commands.iter().any(|c| c == "DATA"));
}

#[test]
fn each_recipient_piece_holds_exactly_one_address() {
    let parsed = recipients("\"Dupont, Paul\" <paul@example.org>; lea@example.org,").unwrap();
    let emails: Vec<String> = parsed.iter().map(|a| a.email.to_string()).collect();
    assert_eq!(emails, ["paul@example.org", "lea@example.org"]);
    for bad in [
        "paul@example.org lea@example.org",
        "Paul <paul@example.org> lea@example.org",
        "paul",
        "paul@",
        "\"paul x\"@example.org",
    ] {
        assert!(recipients(bad).is_err(), "{bad}");
    }
}

#[tokio::test]
async fn too_many_recipients_send_nothing() {
    let to: Vec<String> = (0..=RECIPIENTS_MAX)
        .map(|n| format!("p{n}@example.org"))
        .collect();
    let mail = Outgoing {
        to: to.join(", "),
        cc: String::new(),
        ..reply()
    };
    // No server listens: the mail is refused before any connection.
    let error = outbox(1, "x").send(&mail).await.unwrap_err();
    assert!(error.to_string().contains("recipients at most"), "{error}");
}

#[tokio::test]
async fn a_server_that_takes_the_mail_and_says_nothing_may_have_sent_it() {
    for after_data in [AfterData::Silent, AfterData::Closed] {
        let (port, log) = fake(Script {
            password: "s3cret",
            refuse_recipients: false,
            after_data,
        })
        .await;
        let mut outbox = outbox(port, "s3cret");
        outbox.limit = Duration::from_secs(2);
        let error = outbox.send(&reply()).await.unwrap_err();
        assert!(matches!(error, MailError::MaybeSent), "{error:?}");
        // Given once, never sent again.
        let commands = &log.lock().commands;
        assert_eq!(commands.iter().filter(|c| *c == "DATA").count(), 1);
    }
}

#[tokio::test]
async fn a_server_that_never_greets_has_sent_nothing() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut outbox = outbox(port, "x");
    outbox.limit = Duration::from_millis(500);
    let error = outbox.send(&reply()).await.unwrap_err();
    assert!(matches!(error, MailError::NotSent { .. }), "{error:?}");
    drop(listener);
}
