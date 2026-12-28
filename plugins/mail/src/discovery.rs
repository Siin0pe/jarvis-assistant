//! Thunderbird's autoconfig database: the servers a domain's mail uses,
//! asked over HTTPS by that domain alone when the settings name no IMAP
//! server. Only what this plugin can use with a password is proposed, and
//! nothing is kept or used until the user enters it in « Fonctions ».

use async_trait::async_trait;
use quick_xml::Reader;
use quick_xml::events::Event;
use reqwest::redirect::Policy;

use crate::account::{DEFAULT_PORT, DEFAULT_SMTP_PORT, STARTTLS_PORT, host_name, port_number};
use crate::error::{Proposal, ProposedSecurity, ProposedServer};

/// The base Thunderbird's autoconfig answers from.
const BASE: &str = "https://autoconfig.thunderbird.net/v1.1";

/// The most bytes of an autoconfig response read: past it nothing is proposed.
pub(crate) const AUTOCONFIG_BYTES: usize = 2 * 1024 * 1024;

/// Asks which mail servers a domain uses.
#[async_trait]
pub(crate) trait ServerDirectory: Send + Sync {
    /// The servers Thunderbird's autoconfig proposes for `domain`, only those
    /// this plugin can use; `None` when it answers nothing usable.
    async fn servers(&self, domain: &str) -> Option<Proposal>;
}

/// The Thunderbird autoconfig base, asked over HTTPS with no redirect followed.
#[derive(Debug)]
pub(crate) struct Thunderbird {
    /// The base URL; the tests give their own server.
    base: String,
}

impl Thunderbird {
    /// The public autoconfig base.
    pub(crate) fn new() -> Self {
        Self {
            base: BASE.to_owned(),
        }
    }

    /// The same in the tests, pointed at a server of their own.
    #[cfg(test)]
    fn at(base: String) -> Self {
        Self { base }
    }
}

#[async_trait]
impl ServerDirectory for Thunderbird {
    async fn servers(&self, domain: &str) -> Option<Proposal> {
        // Only an ASCII host name reaches the address; the domain is the only
        // part of the address sent.
        let domain = host_name("address", domain).ok()?.to_ascii_lowercase();
        let client = reqwest::Client::builder()
            .redirect(Policy::none())
            .build()
            .ok()?;
        let url = format!("{}/{domain}", self.base.trim_end_matches('/'));
        let response = client.get(url).send().await.ok()?;
        if !response.status().is_success() {
            return None;
        }
        let body = bounded(response).await?;
        let text = std::str::from_utf8(&body).ok()?;
        let proposal = parse(text)?;
        (proposal.imap.is_some() || proposal.smtp.is_some()).then_some(proposal)
    }
}

/// Reads at most [`AUTOCONFIG_BYTES`]; a larger response proposes nothing.
async fn bounded(mut response: reqwest::Response) -> Option<Vec<u8>> {
    if response
        .content_length()
        .is_some_and(|length| length > AUTOCONFIG_BYTES as u64)
    {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > AUTOCONFIG_BYTES - body.len() {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    Some(body)
}

/// The fields of a server block that the plugin reads.
#[derive(Clone, Copy)]
enum Field {
    Hostname,
    Port,
    SocketType,
    Authentication,
}

/// One `incomingServer` or `outgoingServer` block as it is read.
struct Candidate {
    /// `outgoingServer` when true, `incomingServer` otherwise.
    outgoing: bool,
    /// Its `type` attribute.
    kind: String,
    /// The child element being read, if any.
    field: Option<Field>,
    /// Its text so far.
    text: String,
    host: String,
    port: String,
    socket: String,
    takes_password: bool,
}

impl Candidate {
    fn new(outgoing: bool, kind: String) -> Self {
        Self {
            outgoing,
            kind,
            field: None,
            text: String::new(),
            host: String::new(),
            port: String::new(),
            socket: String::new(),
            takes_password: false,
        }
    }

    /// The server this block describes when the plugin can use it.
    fn usable(self) -> Option<(bool, ProposedServer)> {
        let wanted = if self.outgoing { "smtp" } else { "imap" };
        if !self.kind.eq_ignore_ascii_case(wanted) || !self.takes_password {
            return None;
        }
        let host = host_name("hostname", &self.host).ok()?;
        let (default, security) = match (self.outgoing, self.socket.as_str()) {
            (false, socket) if socket.eq_ignore_ascii_case("SSL") => {
                (DEFAULT_PORT, ProposedSecurity::Tls)
            }
            (true, socket) if socket.eq_ignore_ascii_case("SSL") => {
                (DEFAULT_SMTP_PORT, ProposedSecurity::Tls)
            }
            (true, socket) if socket.eq_ignore_ascii_case("STARTTLS") => {
                (STARTTLS_PORT, ProposedSecurity::StartTls)
            }
            _ => return None,
        };
        let port = if self.port.trim().is_empty() {
            default
        } else {
            port_number("port", Some(self.port), default).ok()?
        };
        Some((
            self.outgoing,
            ProposedServer {
                host,
                port,
                security,
            },
        ))
    }
}

/// Reads an autoconfig document, keeping only the servers the plugin can use.
fn parse(xml: &str) -> Option<Proposal> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut proposal = Proposal::default();
    let mut current: Option<Candidate> = None;
    loop {
        match reader.read_event().ok()? {
            Event::Eof => break,
            Event::Start(start) => {
                let name = start.name();
                match name.as_ref() {
                    "incomingServer" | "outgoingServer" => {
                        let outgoing = name.as_ref() == "outgoingServer";
                        let kind = start
                            .attributes()
                            .filter_map(Result::ok)
                            .find(|attribute| attribute.key.as_ref() == "type")
                            .map(|attribute| attribute.value.as_ref().to_owned())
                            .unwrap_or_default();
                        current = Some(Candidate::new(outgoing, kind));
                    }
                    field @ ("hostname" | "port" | "socketType" | "authentication") => {
                        if let Some(candidate) = current.as_mut() {
                            candidate.field = Some(match field {
                                "hostname" => Field::Hostname,
                                "port" => Field::Port,
                                "socketType" => Field::SocketType,
                                _ => Field::Authentication,
                            });
                            candidate.text.clear();
                        }
                    }
                    _ => {}
                }
            }
            Event::Text(text) => {
                if let Some(candidate) = current.as_mut()
                    && candidate.field.is_some()
                {
                    candidate.text.push_str(&text.xml10_content());
                }
            }
            Event::GeneralRef(reference) => {
                if let Some(candidate) = current.as_mut()
                    && candidate.field.is_some()
                {
                    let decoded = match reference.resolve_char_ref().ok()? {
                        Some(character) => character,
                        None => quick_xml::escape::resolve_predefined_entity(reference.as_ref())?
                            .chars()
                            .next()?,
                    };
                    candidate.text.push(decoded);
                }
            }
            Event::End(end) => match end.name().as_ref() {
                "incomingServer" | "outgoingServer" => {
                    if let Some(candidate) = current.take()
                        && let Some((outgoing, server)) = candidate.usable()
                    {
                        let slot = if outgoing {
                            &mut proposal.smtp
                        } else {
                            &mut proposal.imap
                        };
                        if slot.is_none() {
                            *slot = Some(server);
                        }
                    }
                }
                field @ ("hostname" | "port" | "socketType" | "authentication") => {
                    if let Some(candidate) = current.as_mut() {
                        let text = candidate.text.trim().to_owned();
                        candidate.text.clear();
                        candidate.field = None;
                        match field {
                            "hostname" => candidate.host.push_str(&text),
                            "port" => candidate.port.push_str(&text),
                            "socketType" => candidate.socket.push_str(&text),
                            "authentication" if text.eq_ignore_ascii_case("password-cleartext") => {
                                candidate.takes_password = true;
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    Some(proposal)
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::sync::Arc;

    use parking_lot::Mutex;

    use super::{AUTOCONFIG_BYTES, ServerDirectory, Thunderbird, parse};
    use crate::error::{ProposedSecurity, ProposedServer};

    const CONFIG: &str = r#"<clientConfig version="1.1">
      <emailProvider id="example.org">
        <domain>example.org</domain>
        <incomingServer type="imap">
          <hostname>imap.example.org</hostname>
          <port>993</port>
          <socketType>SSL</socketType>
          <username>%EMAILADDRESS%</username>
          <authentication>OAuth2</authentication>
          <authentication>password-cleartext</authentication>
        </incomingServer>
        <outgoingServer type="smtp">
          <hostname>smtp.example.org</hostname>
          <port>587</port>
          <socketType>STARTTLS</socketType>
          <authentication>password-cleartext</authentication>
        </outgoingServer>
      </emailProvider>
    </clientConfig>"#;

    #[test]
    fn only_manageable_password_servers_are_proposed() {
        let full = parse(CONFIG).unwrap();
        assert_eq!(
            full.imap,
            Some(ProposedServer {
                host: "imap.example.org".into(),
                port: 993,
                security: ProposedSecurity::Tls,
            })
        );
        assert_eq!(
            full.smtp,
            Some(ProposedServer {
                host: "smtp.example.org".into(),
                port: 587,
                security: ProposedSecurity::StartTls,
            })
        );

        let starttls_imap = CONFIG.replace(
            "<socketType>SSL</socketType>",
            "<socketType>STARTTLS</socketType>",
        );
        let proposal = parse(&starttls_imap).unwrap();
        assert_eq!(proposal.imap, None);
        assert_eq!(proposal.smtp, full.smtp);

        let oauth_only = CONFIG.replace(
            "<authentication>password-cleartext</authentication>",
            "<authentication>OAuth2</authentication>",
        );
        let proposal = parse(&oauth_only).unwrap();
        assert_eq!(proposal.imap, None);
        assert_eq!(proposal.smtp, None);
        assert!(proposal.to_string().is_empty());

        let plain_smtp = CONFIG.replace(
            "<socketType>STARTTLS</socketType>",
            "<socketType>plain</socketType>",
        );
        let proposal = parse(&plain_smtp).unwrap();
        assert_eq!(proposal.smtp, None);
    }

    #[test]
    fn a_non_ascii_host_is_refused() {
        let xml = CONFIG.replace(
            "<hostname>imap.example.org</hostname>",
            "<hostname>imap.exämple.org</hostname>",
        );
        let proposal = parse(&xml).unwrap();
        assert_eq!(proposal.imap, None);
        assert!(proposal.smtp.is_some());
    }

    /// Serves `answer` on a local port for one request; returns the base URL
    /// and the path each request asked for.
    fn local_http(answer: Vec<u8>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let paths = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&paths);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().map_while(Result::ok) {
                let mut buffer = [0; 2048];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
                let path = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or_default()
                    .to_owned();
                seen.lock().push(path);
                drop(stream.write_all(&answer));
                drop(stream.flush());
            }
        });
        (format!("http://{address}"), paths)
    }

    fn response(status: &str, content_type: &str, body: &str) -> Vec<u8> {
        format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .into_bytes()
    }

    #[tokio::test]
    async fn the_request_carries_the_domain_alone() {
        let (base, paths) = local_http(response("200 OK", "text/xml", CONFIG));
        let proposal = Thunderbird::at(base).servers("example.org").await.unwrap();
        assert!(proposal.imap.is_some());
        let seen = paths.lock();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0], "/v1.1/example.org");
    }

    #[tokio::test]
    async fn a_oversized_or_redirected_response_or_one_out_of_reach_proposes_nothing() {
        let too_large = format!("<x>{}</x>", "a".repeat(AUTOCONFIG_BYTES));
        let (base, _) = local_http(response("200 OK", "text/xml", &too_large));
        assert_eq!(Thunderbird::at(base).servers("example.org").await, None);

        let padding = "a".repeat(AUTOCONFIG_BYTES);
        let chunked_body = format!("{CONFIG}<!--{padding}-->");
        let chunked = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nTransfer-Encoding: chunked\r\n\
             Connection: close\r\n\r\n{:x}\r\n{chunked_body}\r\n0\r\n\r\n",
            chunked_body.len()
        );
        let (base, _) = local_http(chunked.into_bytes());
        assert_eq!(Thunderbird::at(base).servers("example.org").await, None);

        let redirect = b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/elsewhere\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec();
        let (base, paths) = local_http(redirect);
        assert_eq!(Thunderbird::at(base).servers("example.org").await, None);
        assert_eq!(paths.lock().len(), 1);

        let (base, _) = local_http(response("200 OK", "text/xml", "<not xml"));
        assert_eq!(Thunderbird::at(base).servers("example.org").await, None);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        assert_eq!(Thunderbird::at(base).servers("example.org").await, None);
    }

    #[tokio::test]
    async fn a_non_ascii_domain_is_never_sent() {
        let (base, paths) = local_http(response("200 OK", "text/xml", CONFIG));
        assert_eq!(Thunderbird::at(base).servers("exämple.org").await, None);
        assert!(paths.lock().is_empty());
    }
}
