//! The mail account, from the plugin's settings: the core passes each one as
//! `JARVIS_SETTING_<KEY>`, the password from the system credential store.
//! IMAP reads the mailbox; SMTP, with the same user name and password,
//! sends from it. No server is guessed: the user types them in « Fonctions »,
//! and without an IMAP server the address's domain is kept so the server can
//! ask Thunderbird's autoconfig when a tool is called.

use std::fmt;

use crate::error::MailError;

/// Implicit TLS IMAP's port (RFC 8314, section 7).
pub const DEFAULT_PORT: u16 = 993;
/// Implicit TLS submission's port (RFC 8314, section 7.3).
pub const DEFAULT_SMTP_PORT: u16 = 465;
/// The submission port that starts in clear and asks for STARTTLS
/// (RFC 6409).
pub(crate) const STARTTLS_PORT: u16 = 587;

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
    /// The server's host name, when the user typed it.
    pub host: Option<String>,
    /// The address's domain, kept when no IMAP server is typed so a tool
    /// call can ask Thunderbird's autoconfig.
    pub(crate) domain: Option<String>,
    /// Its port.
    pub port: u16,
    /// The user name.
    pub username: String,
    /// The password.
    pub password: Password,
    /// Where mails are sent from, when the SMTP server is typed.
    pub sender: Option<Sender>,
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
    /// or the password is missing.
    ///
    /// # Errors
    ///
    /// [`MailError::Setting`] when a value is set but not usable.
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
        let host = read("JARVIS_SETTING_HOST")
            .map(|host| host_name("host", &host))
            .transpose()?;
        let domain = if host.is_none() {
            Some(domain_of(&address).to_owned())
        } else {
            None
        };
        let port = port_number("port", read("JARVIS_SETTING_PORT"), DEFAULT_PORT)?;
        let smtp_host = read("JARVIS_SETTING_SMTP_HOST")
            .map(|typed| host_name("smtp_host", &typed))
            .transpose()?;
        let (smtp_port, security) = submission(
            read("JARVIS_SETTING_SMTP_PORT"),
            read("JARVIS_SETTING_SMTP_SECURITY").as_deref(),
        )?;
        Ok(Some(Self {
            host,
            domain,
            port,
            username: read("JARVIS_SETTING_USERNAME").unwrap_or_else(|| address.clone()),
            password: Password(password),
            sender: smtp_host.map(|host| Sender {
                host,
                port: smtp_port,
                security,
                address,
            }),
        }))
    }
}

/// The domain of an address `is_address` accepted.
fn domain_of(address: &str) -> &str {
    address.rsplit_once('@').map_or("", |(_, domain)| domain)
}

/// The host name of setting `key`, trimmed: ASCII letters, digits, dots and
/// hyphens only.
pub(crate) fn host_name(key: &'static str, host: &str) -> Result<String, MailError> {
    let host = host.trim();
    let valid = !host.is_empty()
        && host.is_ascii()
        && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-');
    if !valid {
        return Err(MailError::Setting {
            key,
            reason: "a host name is ASCII letters, digits, dots and hyphens",
        });
    }
    // A copy: the checked name is returned owned.
    Ok(host.to_owned())
}

/// The port of setting `key`, `default` when it is not set.
pub(crate) fn port_number(
    key: &'static str,
    value: Option<String>,
    default: u16,
) -> Result<u16, MailError> {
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
    fn without_a_host_the_account_carries_the_domain_and_names_no_sender() {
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
                account.host.as_deref(),
                account.domain.as_deref(),
                account.port,
                account.username.as_str(),
            ),
            (None, Some("free.fr"), DEFAULT_PORT, "ana@free.fr")
        );
        assert_eq!(account.password.expose(), "s3cret pass");
        assert_eq!(account.sender, None);
    }

    #[test]
    fn a_typed_host_names_no_other_server_and_a_typed_smtp_keeps_its_settings() {
        let mut pairs = vec![
            ("JARVIS_SETTING_ADDRESS", "ana@example.org"),
            ("JARVIS_SETTING_PASSWORD", "x"),
        ];
        let none = Account::from_settings(settings(&pairs)).unwrap().unwrap();
        assert_eq!((none.host, none.sender), (None, None));
        pairs.push(("JARVIS_SETTING_HOST", " imap.example.org "));
        let reader = Account::from_settings(settings(&pairs)).unwrap().unwrap();
        assert_eq!(
            (reader.host.as_deref(), reader.domain, reader.sender),
            (Some("imap.example.org"), None, None)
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
    fn a_known_domain_names_no_server_on_its_own() {
        let account = Account::from_settings(settings(&[
            ("JARVIS_SETTING_ADDRESS", "ana@gmail.com"),
            ("JARVIS_SETTING_PASSWORD", "x"),
            ("JARVIS_SETTING_HOST", "imap.example.org"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(account.sender, None);
        let account = Account::from_settings(settings(&[
            ("JARVIS_SETTING_ADDRESS", "ana@free.fr"),
            ("JARVIS_SETTING_PASSWORD", "x"),
            ("JARVIS_SETTING_SMTP_HOST", "smtp.free.fr"),
        ]))
        .unwrap()
        .unwrap();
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
            ("JARVIS_SETTING_HOST", "imap.exämple.org", "host"),
            ("JARVIS_SETTING_HOST", "imap example.org", "host"),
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
