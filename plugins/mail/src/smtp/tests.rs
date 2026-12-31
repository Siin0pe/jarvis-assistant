//! The SMTP side against a local fake server that speaks just enough SMTP
//! (RFC 5321) and logs what it was sent; no real account.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use parking_lot::Mutex;
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose,
};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::pki_types::PrivateKeyDer;

use super::{
    Account, Duration, MailError, Outbox, Outgoing, Person, RECIPIENTS_MAX, SmtpOutbox, recipients,
};

/// The log's mark for the end of the TLS handshake.
const SECURED: &str = "<TLS>";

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

/// One session of the fake server, over STARTTLS when it has an `acceptor`.
async fn session(
    mut stream: TcpStream,
    script: Script,
    written: Arc<Mutex<Log>>,
    acceptor: Option<TlsAcceptor>,
) {
    stream.write_all(b"220 fake ESMTP\r\n").await.unwrap();
    let Some(acceptor) = acceptor else {
        return dialog(stream, script, written).await;
    };
    // In clear: nothing but the way to TLS.
    let mut clear = BufReader::new(stream);
    loop {
        let mut line = String::new();
        if clear.read_line(&mut line).await.unwrap() == 0 {
            return;
        }
        let command = line.trim_end().to_owned();
        written.lock().commands.push(command.clone());
        if command == "STARTTLS" {
            clear.write_all(b"220 go on\r\n").await.unwrap();
            break;
        }
        clear
            .write_all(b"250-fake\r\n250 STARTTLS\r\n")
            .await
            .unwrap();
    }
    // A client that refuses the certificate ends the handshake.
    let Ok(stream) = acceptor.accept(clear.into_inner()).await else {
        return;
    };
    written.lock().commands.push(SECURED.to_owned());
    dialog(stream, script, written).await;
}

/// The commands after the greeting, until the client leaves. Each answer is
/// flushed: TLS keeps what is written until then.
async fn dialog(stream: impl AsyncRead + AsyncWrite, script: Script, written: Arc<Mutex<Log>>) {
    let (read, mut write) = tokio::io::split(stream);
    let mut lines = BufReader::new(read).lines();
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
            write.flush().await.unwrap();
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
            write.flush().await.unwrap();
            break;
        } else {
            b"250 ok\r\n"
        };
        write.write_all(answer).await.unwrap();
        write.flush().await.unwrap();
    }
}

/// Serves SMTP sessions on a local port; returns the port and the log.
async fn fake(script: Script) -> (u16, Arc<Mutex<Log>>) {
    serve(script, None).await
}

async fn serve(script: Script, acceptor: Option<TlsAcceptor>) -> (u16, Arc<Mutex<Log>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let log = Arc::new(Mutex::new(Log::default()));
    let written = Arc::clone(&log);
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let written = Arc::clone(&written);
            tokio::spawn(session(stream, script, written, acceptor.clone()));
        }
    });
    (port, log)
}

/// The test account, its SMTP server at `host`:`port`.
fn account(host: &str, port: u16, password: &str, security: Option<&str>) -> Account {
    Account::from_settings(|key| match key {
        "JARVIS_SETTING_ADDRESS" => Some("ana@example.org".to_owned()),
        "JARVIS_SETTING_HOST" => Some("imap.example.org".to_owned()),
        "JARVIS_SETTING_PASSWORD" => Some(password.to_owned()),
        "JARVIS_SETTING_SMTP_HOST" => Some(host.to_owned()),
        "JARVIS_SETTING_SMTP_PORT" => Some(port.to_string()),
        "JARVIS_SETTING_SMTP_SECURITY" => security.map(str::to_owned),
        _ => None,
    })
    .unwrap()
    .unwrap()
}

fn outbox(port: u16, password: &str) -> SmtpOutbox {
    SmtpOutbox::plain(&account("127.0.0.1", port, password, None)).unwrap()
}

/// A TLS server's side for `localhost`, and the root certificate that signed
/// its own, both made for this run.
fn server_tls() -> (TlsAcceptor, Vec<u8>) {
    let root_key = KeyPair::generate().unwrap();
    let mut root = CertificateParams::new(Vec::new()).unwrap();
    root.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    root.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    // A name of its own: under `rcgen`'s default, shared with the server's,
    // OpenSSL takes the server's certificate for a self-signed one.
    root.distinguished_name
        .push(DnType::CommonName, "test root");
    let root_der = root.self_signed(&root_key).unwrap().der().to_vec();
    let issuer = Issuer::new(root, root_key);

    let key = KeyPair::generate().unwrap();
    let mut server = CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
    server.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let certificate = server.signed_by(&key, &issuer).unwrap();

    // The one provider `rustls` is built with here (`ring`) is the default.
    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(
            vec![certificate.der().clone()],
            PrivateKeyDer::Pkcs8(key.serialize_der().into()),
        )
        .unwrap();
    (TlsAcceptor::from(Arc::new(config)), root_der)
}

const QUEUED: Script = Script {
    password: "s3cret",
    refuse_recipients: false,
    after_data: AfterData::Queued,
};

fn reply() -> Outgoing {
    Outgoing {
        to: vec![Person {
            name: Some("Dupont, Paul".into()),
            email: "paul@example.org".into(),
        }],
        cc: vec![Person {
            name: None,
            email: "lea@example.org".into(),
        }],
        subject: "Re: Devis n° 42".into(),
        body: "Bonjour Paul,\nC'est d'accord.\n".into(),
        in_reply_to: Some("m1@example.org".into()),
        references: vec!["root@example.org".into(), "m1@example.org".into()],
    }
}

#[tokio::test]
async fn a_mail_goes_to_its_recipients_with_its_reply_headers() {
    let (port, log) = fake(QUEUED).await;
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
    let (port, log) = fake(QUEUED).await;
    for password in ["wrong", "account-password"] {
        let error = outbox(port, password).send(&reply()).await.unwrap_err();
        assert!(matches!(error, MailError::Login), "{password}: {error:?}");
        assert!(error.to_string().contains("app password"), "{error}");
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

#[tokio::test]
async fn a_starttls_account_on_any_port_sends_once_secured() {
    let (acceptor, root) = server_tls();
    // An ephemeral port: neither 587 nor 465, only the setting says STARTTLS.
    let (port, log) = serve(QUEUED, Some(acceptor)).await;
    let account = account("localhost", port, "s3cret", Some("starttls"));
    let mut outbox = SmtpOutbox::new(&account).unwrap();
    outbox.root = Some(root);
    let sent = outbox.send(&reply()).await.unwrap();
    assert_eq!(sent.recipients, ["paul@example.org", "lea@example.org"]);
    let log = log.lock();
    let secured = log.commands.iter().position(|c| c == SECURED).unwrap();
    let login = log
        .commands
        .iter()
        .position(|c| c.starts_with("AUTH"))
        .unwrap();
    assert!(secured < login, "{:?}", log.commands);
    assert!(log.data.contains("From: ana@example.org"), "{}", log.data);
}

#[tokio::test]
async fn an_untrusted_certificate_gets_no_password_and_no_mail() {
    let (acceptor, _root) = server_tls();
    let (port, log) = serve(QUEUED, Some(acceptor)).await;
    let account = account("localhost", port, "s3cret", Some("starttls"));
    let error = SmtpOutbox::new(&account)
        .unwrap()
        .send(&reply())
        .await
        .unwrap_err();
    assert!(matches!(error, MailError::NotSent { .. }), "{error:?}");
    assert!(error.to_string().contains("certificate"), "{error}");
    let log = log.lock();
    assert!(
        log.commands.iter().any(|c| c == "STARTTLS")
            && !log
                .commands
                .iter()
                .any(|c| c.starts_with("AUTH") || c.starts_with("MAIL FROM")),
        "{:?}",
        log.commands
    );
}

#[tokio::test]
async fn a_server_without_starttls_gets_no_password_and_no_mail() {
    let (port, log) = fake(QUEUED).await;
    let account = account("127.0.0.1", port, "s3cret", Some("starttls"));
    let error = SmtpOutbox::new(&account)
        .unwrap()
        .send(&reply())
        .await
        .unwrap_err();
    let text = error.to_string();
    assert!(matches!(error, MailError::NotSent { .. }), "{error:?}");
    assert!(text.contains("encryption and port"), "{text}");
    let log = log.lock();
    assert!(
        !log.commands
            .iter()
            .any(|c| c.starts_with("AUTH") || c.starts_with("MAIL FROM")),
        "{:?}",
        log.commands
    );
}

#[test]
fn each_recipient_holds_exactly_one_address() {
    let parsed = recipients(&[
        Person {
            name: Some("Dupont, Paul".into()),
            email: "paul@example.org".into(),
        },
        Person {
            name: None,
            email: "lea@example.org".into(),
        },
    ])
    .unwrap();
    let emails: Vec<String> = parsed.iter().map(|a| a.email.to_string()).collect();
    assert_eq!(emails, ["paul@example.org", "lea@example.org"]);
    assert_eq!(parsed[0].name.as_deref(), Some("Dupont, Paul"));
    assert_eq!(parsed[1].name, None);
}

#[test]
fn two_addresses_in_one_recipient_are_refused() {
    for bad in [
        "paul@example.org lea@example.org",
        "paul@example.org, lea@example.org",
        "Paul <paul@example.org> lea@example.org",
        "Paul <paul@example.org>",
        "paul",
        "paul@",
        "\"paul x\"@example.org",
    ] {
        assert!(
            recipients(&[Person {
                name: None,
                email: bad.into(),
            }])
            .is_err(),
            "{bad}"
        );
    }
}

#[tokio::test]
async fn too_many_recipients_send_nothing() {
    let to: Vec<Person> = (0..=RECIPIENTS_MAX)
        .map(|n| Person {
            name: None,
            email: format!("p{n}@example.org"),
        })
        .collect();
    let mail = Outgoing {
        to,
        cc: Vec::new(),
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
