//! The mail account, from the plugin's settings: the core passes each one as
//! `JARVIS_SETTING_<KEY>`, the password from the system credential store.
//! IMAP reads the mailbox; SMTP, with the same user name and password,
//! sends from it. The address and the password are enough for a provider of
//! the table (`providers`).

use std::fmt;

use crate::error::MailError;
use crate::providers;

/// Implicit TLS IMAP's port (RFC 8314, section 7).
pub const DEFAULT_PORT: u16 = 993;
/// Implicit TLS submission's port (RFC 8314, section 7.3).
pub const DEFAULT_SMTP_PORT: u16 = 465;
/// The submission port that starts in clear and asks for STARTTLS
/// (RFC 6409).
const STARTTLS_PORT: u16 = 587;

/// The password, kept out of every `Debug` and log line.
#[derive(Clone, PartialEq, Eq)]
pub struct Password(String);

impl Password {
    /// Its text, for the login command only.
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Password(…)")
    }
}

/// An IMAP account reached over implicit TLS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// The server's host name.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// The user name.
    pub username: String,
    /// The password.
    pub password: Password,
    /// Where mails are sent from, when the SMTP server is known.
    pub sender: Option<Sender>,
    /// What to add when the server refuses the password, empty for most.
    pub login_help: &'static str,
}

/// How the SMTP connection is protected. No mail ever leaves in clear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Security {
    /// TLS from the first byte.
    Implicit,
    /// STARTTLS, required before the login.
    StartTls,
    /// No TLS: the tests' local server only.
    #[cfg(test)]
    Plain,
}

/// The SMTP server that sends the account's mails, and the address they
/// come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sender {
    /// The server's host name.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// How the connection to it is protected.
    pub security: Security,
    /// The address mails come from.
    pub address: String,
}

impl Account {
    /// The account the settings name, read through `setting` (the process's
    /// environment in the server, a map in tests): `None` when the address
    /// or the password is missing. A server the user typed wins over the
    /// provider's.
    ///
    /// # Errors
    ///
    /// [`MailError::Setting`] when a value is set but not usable, or when no
    /// IMAP server is typed for an address of an unknown provider.
    pub fn from_settings(
        setting: impl Fn(&str) -> Option<String>,
    ) -> Result<Option<Self>, MailError> {
        let read = |key: &str| {
            setting(key)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        // A password keeps its spaces.
        let (Some(address), Some(password)) = (
            read("JARVIS_SETTING_ADDRESS"),
            setting("JARVIS_SETTING_PASSWORD").filter(|value| !value.is_empty()),
        ) else {
            return Ok(None);
        };
        if !is_address(&address) {
            return Err(MailError::Setting {
                key: "address",
                reason: "an address is name@domain, without spaces",
            });
        }
        let provider = providers::of_address(&address);
        let host = match (read("JARVIS_SETTING_HOST"), provider) {
            (Some(host), _) => host_name("host", &host)?,
            (None, Some(provider)) => provider.imap.to_owned(),
            (None, None) => {
                return Err(MailError::Setting {
                    key: "host",
                    reason: "the server of this address's provider is not known: the user enters \
                             the IMAP server, and the SMTP server to send",
                });
            }
        };
        let port = port_number("port", read("JARVIS_SETTING_PORT"), DEFAULT_PORT)?;
        // The provider's SMTP server only with its IMAP one: a password typed
        // for another server never goes to it.
        let smtp_host = match read("JARVIS_SETTING_SMTP_HOST") {
            Some(typed) => Some(host_name("smtp_host", &typed)?),
            None => provider
                .filter(|provider| host.eq_ignore_ascii_case(provider.imap))
                .map(|provider| provider.smtp.to_owned()),
        };
        let (smtp_port, security) = submission(
            read("JARVIS_SETTING_SMTP_PORT"),
            read("JARVIS_SETTING_SMTP_SECURITY").as_deref(),
        )?;
        let login_help = providers::of_server(&host).map_or("", |provider| provider.login_help);
        Ok(Some(Self {
            host,
            port,
            username: read("JARVIS_SETTING_USERNAME").unwrap_or_else(|| address.clone()),
            password: Password(password),
            sender: smtp_host.map(|host| Sender {
                host,
                port: smtp_port,
                security,
                address,
            }),
            login_help,
        }))
    }
}

/// The host name of setting `key`, trimmed.
fn host_name(key: &'static str, host: &str) -> Result<String, MailError> {
    let host = host.trim();
    if host
        .chars()
        .any(|c| c.is_whitespace() || c == '/' || c == ':')
    {
        return Err(MailError::Setting {
            key,
            reason: "a host name holds no space, slash or colon",
        });
    }
    Ok(host.to_owned())
}

/// The port of setting `key`, `default` when it is not set.
fn port_number(key: &'static str, value: Option<String>, default: u16) -> Result<u16, MailError> {
    match value {
        None => Ok(default),
        Some(port) => port
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|port| *port != 0)
            .ok_or(MailError::Setting {
                key,
                reason: "a port is a whole number from 1 to 65535",
            }),
    }
}

/// The SMTP port and its protection, from the settings `smtp_port` and
/// `smtp_security`. `auto`, the default, takes STARTTLS on port 587 and TLS
/// at once on any other; an empty port is the chosen protection's own.
fn submission(port: Option<String>, security: Option<&str>) -> Result<(u16, Security), MailError> {
    let chosen = match security {
        None | Some("auto") => None,
        Some("tls") => Some(Security::Implicit),
        Some("starttls") => Some(Security::StartTls),
        Some(_) => {
            return Err(MailError::Setting {
                key: "smtp_security",
                reason: "the encryption is auto, tls or starttls",
            });
        }
    };
    let default = if chosen == Some(Security::StartTls) {
        STARTTLS_PORT
    } else {
        DEFAULT_SMTP_PORT
    };
    let port = port_number("smtp_port", port, default)?;
    let security = chosen.unwrap_or(if port == STARTTLS_PORT {
        Security::StartTls
    } else {
        Security::Implicit
    });
    Ok((port, security))
}

/// Whether `text` reads as one address, `name@domain`: the SMTP side
/// checks it fully.
fn is_address(text: &str) -> bool {
    let mut parts = text.split('@');
    matches!(
        (parts.next(), parts.next(), parts.next()),
        (Some(local), Some(domain), None)
            if !local.is_empty() && domain.contains('.') && !text.chars().any(char::is_whitespace)
    )
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        Account, DEFAULT_PORT, DEFAULT_SMTP_PORT, MailError, Security, Sender, submission,
    };

    fn settings(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |key| map.get(key).cloned()
    }

    #[test]
    fn an_address_and_a_password_are_enough_for_a_known_provider() {
        let none = Account::from_settings(settings(&[("JARVIS_SETTING_ADDRESS", "ana@free.fr")]));
        assert!(matches!(none, Ok(None)));
        let account = Account::from_settings(settings(&[
            ("JARVIS_SETTING_ADDRESS", " ana@free.fr "),
            ("JARVIS_SETTING_PASSWORD", "s3cret pass"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(
            (
                account.host.as_str(),
                account.port,
                account.username.as_str()
            ),
            ("imap.free.fr", DEFAULT_PORT, "ana@free.fr")
        );
        assert_eq!(account.password.expose(), "s3cret pass");
        assert_eq!(account.login_help, "");
        assert_eq!(
            account.sender,
            Some(Sender {
                host: "smtp.free.fr".into(),
                port: DEFAULT_SMTP_PORT,
                security: Security::Implicit,
                address: "ana@free.fr".into(),
            })
        );
    }

    #[test]
    fn an_unknown_provider_needs_its_servers_typed_and_none_is_guessed() {
        let mut pairs = vec![
            ("JARVIS_SETTING_ADDRESS", "ana@example.org"),
            ("JARVIS_SETTING_PASSWORD", "x"),
        ];
        assert!(matches!(
            Account::from_settings(settings(&pairs)),
            Err(MailError::Setting { key: "host", .. })
        ));
        pairs.push(("JARVIS_SETTING_HOST", " imap.example.org "));
        let reader = Account::from_settings(settings(&pairs)).unwrap().unwrap();
        assert_eq!(
            (reader.host.as_str(), reader.sender),
            ("imap.example.org", None)
        );
        pairs.push(("JARVIS_SETTING_SMTP_HOST", "smtp.example.org"));
        pairs.push(("JARVIS_SETTING_SMTP_PORT", "587"));
        pairs.push(("JARVIS_SETTING_USERNAME", "ana"));
        let account = Account::from_settings(settings(&pairs)).unwrap().unwrap();
        assert_eq!(account.username, "ana");
        let sender = account.sender.unwrap();
        assert_eq!(
            (sender.host.as_str(), sender.port),
            ("smtp.example.org", 587)
        );
    }

    #[test]
    fn a_password_typed_for_another_server_never_goes_to_the_providers_smtp() {
        let account = Account::from_settings(settings(&[
            ("JARVIS_SETTING_ADDRESS", "ana@gmail.com"),
            ("JARVIS_SETTING_PASSWORD", "x"),
            ("JARVIS_SETTING_HOST", "imap.example.org"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(account.sender, None);
    }

    #[test]
    fn a_gmail_server_typed_for_another_domain_gives_gmails_help() {
        let account = Account::from_settings(settings(&[
            ("JARVIS_SETTING_ADDRESS", "ana@example.org"),
            ("JARVIS_SETTING_PASSWORD", "x"),
            ("JARVIS_SETTING_HOST", "imap.gmail.com"),
        ]))
        .unwrap()
        .unwrap();
        assert!(account.login_help.contains("/apppasswords"));
    }

    #[test]
    fn a_bad_address_port_or_host_is_refused() {
        let base = [
            ("JARVIS_SETTING_ADDRESS", "ana@free.fr"),
            ("JARVIS_SETTING_PASSWORD", "x"),
        ];
        for (key, value, named) in [
            ("JARVIS_SETTING_ADDRESS", "ana at free.fr", "address"),
            ("JARVIS_SETTING_PORT", "0", "port"),
            ("JARVIS_SETTING_PORT", "99999", "port"),
            ("JARVIS_SETTING_SMTP_PORT", "abc", "smtp_port"),
            ("JARVIS_SETTING_HOST", "imaps://imap.example", "host"),
            ("JARVIS_SETTING_SMTP_HOST", "smtp.example:465", "smtp_host"),
        ] {
            let mut pairs = base.to_vec();
            pairs.retain(|(known, _)| *known != key);
            pairs.push((key, value));
            assert!(
                matches!(
                    Account::from_settings(settings(&pairs)),
                    Err(MailError::Setting { key, .. }) if key == named
                ),
                "{value}"
            );
        }
    }

    #[test]
    fn the_encryption_setting_and_the_port_name_the_protection() {
        use Security::{Implicit, StartTls};

        for (security, port, expected) in [
            (None, None, (465, Implicit)),
            (None, Some("587"), (587, StartTls)),
            (None, Some("2525"), (2525, Implicit)),
            (Some("auto"), Some("587"), (587, StartTls)),
            (Some("auto"), Some("25"), (25, Implicit)),
            (Some("tls"), None, (465, Implicit)),
            (Some("tls"), Some("587"), (587, Implicit)),
            (Some("starttls"), None, (587, StartTls)),
            (Some("starttls"), Some("2525"), (2525, StartTls)),
        ] {
            let got = submission(port.map(str::to_owned), security);
            assert_eq!(got.ok(), Some(expected), "{security:?} {port:?}");
        }
    }

    #[test]
    fn an_unknown_encryption_is_refused() {
        for value in ["none", "STARTTLS", "ssl"] {
            let account = Account::from_settings(settings(&[
                ("JARVIS_SETTING_ADDRESS", "ana@free.fr"),
                ("JARVIS_SETTING_PASSWORD", "x"),
                ("JARVIS_SETTING_SMTP_SECURITY", value),
            ]));
            assert!(
                matches!(
                    account,
                    Err(MailError::Setting {
                        key: "smtp_security",
                        ..
                    })
                ),
                "{value}"
            );
        }
    }

    #[test]
    fn the_password_never_shows_in_debug() {
        let account = Account::from_settings(settings(&[
            ("JARVIS_SETTING_ADDRESS", "ana@free.fr"),
            ("JARVIS_SETTING_PASSWORD", "marker-7f3a"),
        ]))
        .unwrap()
        .unwrap();
        assert!(!format!("{account:?}").contains("marker-7f3a"));
    }
}
