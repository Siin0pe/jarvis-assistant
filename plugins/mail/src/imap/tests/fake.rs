//! A scripted IMAP server over an in-memory pipe: the commands the adapter
//! sends, answered from folders held in memory, every command recorded.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use parking_lot::Mutex;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};

/// A mail the fake holds.
#[derive(Debug, Clone)]
pub(super) struct FakeMail {
    pub(super) uid: u32,
    pub(super) seen: bool,
    pub(super) raw: String,
}

/// The fake's state, shared with the test.
#[derive(Debug, Default)]
pub(super) struct State {
    /// Folders by encoded name, with their LIST attributes.
    pub(super) folders: BTreeMap<String, (String, Vec<FakeMail>)>,
    /// Every command line received, the SASL answer left out.
    pub(super) log: Vec<String>,
}

/// The fake server's settings.
pub(super) struct Fake {
    pub(super) capabilities: &'static str,
    pub(super) user: &'static str,
    pub(super) password: &'static str,
    pub(super) state: Arc<Mutex<State>>,
}

/// A mail's raw text.
pub(super) fn raw(
    from: &str,
    subject: &str,
    id: &str,
    references: Option<&str>,
    body: &str,
) -> String {
    let refs = references.map_or(String::new(), |r| {
        format!("References: <{r}>\r\nIn-Reply-To: <{r}>\r\n")
    });
    format!(
        "From: {from}\r\nTo: ana@example.org\r\nSubject: {subject}\r\nDate: Fri, 11 Dec 2026 09:30:00 +0100\r\nMessage-ID: <{id}>\r\n{refs}Content-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n"
    )
}

impl Fake {
    /// Serves one connection until `LOGOUT` or the pipe closes.
    pub(super) async fn serve(self, stream: DuplexStream) {
        let (read, mut write) = tokio::io::split(stream);
        let mut lines = BufReader::new(read);
        let mut selected: Option<String> = None;
        write.write_all(b"* OK fake IMAP ready\r\n").await.unwrap();
        loop {
            let mut line = String::new();
            if lines.read_line(&mut line).await.unwrap_or(0) == 0 {
                return;
            }
            let line = line.trim_end().to_owned();
            self.state.lock().log.push(line.clone());
            let (tag, command) = line.split_once(' ').unwrap();
            let upper = command.to_ascii_uppercase();
            let reply = if upper == "CAPABILITY" {
                format!(
                    "* CAPABILITY IMAP4rev1 {}\r\n{tag} OK done\r\n",
                    self.capabilities
                )
            } else if upper == "AUTHENTICATE PLAIN" {
                write.write_all(b"+ \r\n").await.unwrap();
                let mut answer = String::new();
                lines.read_line(&mut answer).await.unwrap();
                let decoded = STANDARD.decode(answer.trim_end()).unwrap();
                let expected = format!("\0{}\0{}", self.user, self.password);
                if decoded == expected.as_bytes() {
                    format!("{tag} OK logged in\r\n")
                } else {
                    format!("{tag} NO [AUTHENTICATIONFAILED] wrong\r\n")
                }
            } else if upper.starts_with("LOGIN ") {
                let expected = format!("LOGIN \"{}\" \"{}\"", self.user, self.password);
                if command == expected {
                    format!("{tag} OK logged in\r\n")
                } else {
                    format!("{tag} NO wrong\r\n")
                }
            } else if upper == "LIST \"\" \"*\"" {
                let state = self.state.lock();
                let mut out = String::new();
                for (name, (attributes, _)) in &state.folders {
                    write!(out, "* LIST ({attributes}) \"/\" \"{name}\"\r\n").unwrap();
                }
                write!(out, "{tag} OK listed\r\n").unwrap();
                out
            } else if upper.starts_with("SELECT ") || upper.starts_with("EXAMINE ") {
                let name = unquote(command.split_once(' ').unwrap().1);
                let state = self.state.lock();
                match state.folders.get(&name) {
                    Some((_, mails)) => {
                        selected = Some(name);
                        format!("* {} EXISTS\r\n{tag} OK opened\r\n", mails.len())
                    }
                    None => format!("{tag} NO no such folder\r\n"),
                }
            } else if upper.starts_with("FETCH ") || upper.starts_with("UID FETCH ") {
                self.fetch(tag, command, selected.as_deref().unwrap())
            } else if upper.starts_with("UID SEARCH ") {
                self.search(
                    tag,
                    &command["UID SEARCH ".len()..],
                    selected.as_deref().unwrap(),
                )
            } else if upper.starts_with("UID MOVE ") {
                if self.capabilities.contains("MOVE") {
                    self.move_mails(
                        tag,
                        &command["UID MOVE ".len()..],
                        selected.as_deref().unwrap(),
                    )
                } else {
                    format!("{tag} BAD unknown command\r\n")
                }
            } else if upper == "LOGOUT" {
                write
                    .write_all(format!("* BYE bye\r\n{tag} OK out\r\n").as_bytes())
                    .await
                    .unwrap();
                return;
            } else {
                format!("{tag} BAD unknown command\r\n")
            };
            write.write_all(reply.as_bytes()).await.unwrap();
        }
    }

    fn fetch(&self, tag: &str, command: &str, folder: &str) -> String {
        let by_uid = command.to_ascii_uppercase().starts_with("UID ");
        let rest = if by_uid {
            &command[10..]
        } else {
            &command[6..]
        };
        let (range, items) = rest.split_once(' ').unwrap();
        let mut state = self.state.lock();
        let mails = &mut state.folders.get_mut(folder).unwrap().1;
        let picked: Vec<usize> = if by_uid {
            let uids: Vec<u32> = range.split(',').map(|u| u.parse().unwrap()).collect();
            (0..mails.len())
                .filter(|i| uids.contains(&mails[*i].uid))
                .collect()
        } else {
            let (a, b) = range.split_once(':').unwrap();
            let (a, b): (usize, usize) = (a.parse().unwrap(), b.parse().unwrap());
            (a - 1..b).collect()
        };
        let headers = items.contains("HEADER.FIELDS");
        let mut out = String::new();
        for index in picked {
            let mail = &mut mails[index];
            if !items.contains("PEEK") {
                mail.seen = true;
            }
            let (section, data) = if headers {
                let end = mail.raw.find("\r\n\r\n").unwrap() + 4;
                (
                    "BODY[HEADER.FIELDS (FROM TO SUBJECT DATE MESSAGE-ID IN-REPLY-TO REFERENCES)]"
                        .to_owned(),
                    mail.raw[..end].to_owned(),
                )
            } else {
                ("BODY[]<0>".to_owned(), mail.raw.clone())
            };
            let flags = if mail.seen { "\\Seen" } else { "" };
            write!(
                out,
                "* {} FETCH (UID {} FLAGS ({flags}) {section} {{{}}}\r\n{data})\r\n",
                index + 1,
                mail.uid,
                data.len()
            )
            .unwrap();
        }
        write!(out, "{tag} OK fetched\r\n").unwrap();
        out
    }

    fn search(&self, tag: &str, criteria: &str, folder: &str) -> String {
        let state = self.state.lock();
        let mails = &state.folders[folder].1;
        let quoted: Vec<String> = criteria
            .split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect();
        let found: Vec<String> = mails
            .iter()
            .filter(|mail| {
                if criteria == "UNSEEN" {
                    return !mail.seen;
                }
                let header = |name: &str| {
                    mail.raw
                        .lines()
                        .find(|line| line.starts_with(name))
                        .unwrap_or_default()
                        .to_owned()
                };
                let id = &quoted[0];
                header("Message-ID:").contains(id.as_str())
                    || (criteria.starts_with("OR ") && header("References:").contains(id.as_str()))
            })
            .map(|mail| mail.uid.to_string())
            .collect();
        format!("* SEARCH {}\r\n{tag} OK searched\r\n", found.join(" "))
    }

    fn move_mails(&self, tag: &str, rest: &str, folder: &str) -> String {
        let (uids, to) = rest.split_once(' ').unwrap();
        let to = unquote(to);
        let uids: Vec<u32> = uids.split(',').map(|u| u.parse().unwrap()).collect();
        let mut state = self.state.lock();
        if !state.folders.contains_key(&to) {
            return format!("{tag} NO [TRYCREATE] no such folder\r\n");
        }
        let source = &mut state.folders.get_mut(folder).unwrap().1;
        let (moved, kept): (Vec<FakeMail>, Vec<FakeMail>) =
            source.drain(..).partition(|mail| uids.contains(&mail.uid));
        *source = kept;
        let target = &mut state.folders.get_mut(&to).unwrap().1;
        let first = target.iter().map(|mail| mail.uid).max().unwrap_or(0) + 1;
        for (uid, mut mail) in (first..).zip(moved) {
            mail.uid = uid;
            target.push(mail);
        }
        format!("{tag} OK moved\r\n")
    }
}

fn unquote(text: &str) -> String {
    text.trim_matches('"')
        .replace("\\\"", "\"")
        .replace("\\\\", "\\")
}
