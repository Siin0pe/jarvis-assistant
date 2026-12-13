//! The mail account, from the plugin's settings: the core passes each one as
//! `JARVIS_SETTING_<KEY>`, the password from the system credential store.
//! IMAP reads the mailbox; SMTP, with the same user name and password,
//! sends from it once its server is set.

use std::fmt;

use crate::error::MailError;

/// Implicit TLS IMAP's port (RFC 8314, section 7).
pub const DEFAULT_PORT: u16 = 993;
/// Implicit TLS submission's port (RFC 8314, section 7.3).
pub const DEFAULT_SMTP_PORT: u16 = 465;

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
    /// Where mails are sent from, when the SMTP server is set.
    pub sender: Option<Sender>,
}

/// The SMTP server that sends the account's mails, and the address they
/// come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sender {
    /// The server's host name.
    pub host: String,
    /// Its port: 587 asks for STARTTLS, any other port speaks TLS at once.
    pub port: u16,
    /// The address mails come from: the `address` setting, else the user
    /// name when it is an address.
    pub address: String,
}

impl Account {
    /// The account the settings name, read through `setting` (the process's
    /// environment in the server, a map in tests): `None` when the host,
    /// the user name or the password is missing.
    ///
    /// # Errors
    ///
    /// [`MailError::Setting`] when a value is set but not usable.
    pub fn from_settings(
        setting: impl Fn(&str) -> Option<String>,
    ) -> Result<Option<Self>, MailError> {
        let read = |key: &str| setting(key).filter(|value| !value.trim().is_empty());
        let (Some(host), Some(username), Some(password)) = (
            read("JARVIS_SETTING_HOST"),
            read("JARVIS_SETTING_USERNAME"),
            setting("JARVIS_SETTING_PASSWORD").filter(|value| !value.is_empty()),
        ) else {
            return Ok(None);
        };
        let host = host_name("host", &host)?;
        let port = port_number("port", read("JARVIS_SETTING_PORT"), DEFAULT_PORT)?;
        let username = username.trim().to_owned();
        let sender = match read("JARVIS_SETTING_SMTP_HOST") {
            None => None,
            Some(smtp_host) => {
                let address = read("JARVIS_SETTING_ADDRESS")
                    .map(|address| address.trim().to_owned())
                    .or_else(|| username.contains('@').then(|| username.clone()))
                    .ok_or(MailError::Setting {
                        key: "address",
                        reason: "mails need the address they come from, and the user name is not one",
                    })?;
                if !is_address(&address) {
                    return Err(MailError::Setting {
                        key: "address",
                        reason: "an address is name@domain, without spaces",
                    });
                }
                Some(Sender {
                    host: host_name("smtp_host", &smtp_host)?,
                    port: port_number(
                        "smtp_port",
                        read("JARVIS_SETTING_SMTP_PORT"),
                        DEFAULT_SMTP_PORT,
                    )?,
                    address,
                })
            }
        };
        Ok(Some(Self {
            host,
            port,
            username,
            password: Password(password),
            sender,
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

    use super::*;

    fn settings(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |key| map.get(key).cloned()
    }

    #[test]
    fn an_account_needs_a_host_a_user_name_and_a_password() {
        let none = Account::from_settings(settings(&[("JARVIS_SETTING_HOST", "imap.example")]));
        assert!(matches!(none, Ok(None)));
        let account = Account::from_settings(settings(&[
            ("JARVIS_SETTING_HOST", " imap.example "),
            ("JARVIS_SETTING_USERNAME", "ana"),
            ("JARVIS_SETTING_PASSWORD", "s3cret pass"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(account.host, "imap.example");
        assert_eq!(account.port, DEFAULT_PORT);
        assert_eq!(account.password.expose(), "s3cret pass");
    }

    #[test]
    fn a_bad_port_or_host_is_refused() {
        let base = [
            ("JARVIS_SETTING_HOST", "imap.example"),
            ("JARVIS_SETTING_USERNAME", "ana"),
            ("JARVIS_SETTING_PASSWORD", "x"),
        ];
        for port in ["0", "99999", "abc"] {
            let mut pairs = base.to_vec();
            pairs.push(("JARVIS_SETTING_PORT", port));
            assert!(
                matches!(
                    Account::from_settings(settings(&pairs)),
                    Err(MailError::Setting { key: "port", .. })
                ),
                "{port}"
            );
        }
        let mut pairs = base.to_vec();
        pairs[0] = ("JARVIS_SETTING_HOST", "imaps://imap.example");
        assert!(matches!(
            Account::from_settings(settings(&pairs)),
            Err(MailError::Setting { key: "host", .. })
        ));
    }

    #[test]
    fn the_sender_needs_an_smtp_server_and_an_address() {
        let base = [
            ("JARVIS_SETTING_HOST", "imap.example.org"),
            ("JARVIS_SETTING_USERNAME", "ana@example.org"),
            ("JARVIS_SETTING_PASSWORD", "x"),
        ];
        let reader = Account::from_settings(settings(&base)).unwrap().unwrap();
        assert_eq!(reader.sender, None);
        let mut pairs = base.to_vec();
        pairs.push(("JARVIS_SETTING_SMTP_HOST", " smtp.example.org "));
        let sender = Account::from_settings(settings(&pairs))
            .unwrap()
            .unwrap()
            .sender
            .unwrap();
        assert_eq!(
            sender,
            Sender {
                host: "smtp.example.org".into(),
                port: DEFAULT_SMTP_PORT,
                address: "ana@example.org".into(),
            }
        );
        // A user name that is not an address needs the address setting.
        pairs[1] = ("JARVIS_SETTING_USERNAME", "ana");
        assert!(matches!(
            Account::from_settings(settings(&pairs)),
            Err(MailError::Setting { key: "address", .. })
        ));
        pairs.push(("JARVIS_SETTING_ADDRESS", "ana@example.org"));
        pairs.push(("JARVIS_SETTING_SMTP_PORT", "587"));
        let sender = Account::from_settings(settings(&pairs))
            .unwrap()
            .unwrap()
            .sender
            .unwrap();
        assert_eq!(
            (sender.port, sender.address.as_str()),
            (587, "ana@example.org")
        );
        let last = pairs.len() - 2;
        pairs[last] = ("JARVIS_SETTING_ADDRESS", "ana at example.org");
        assert!(matches!(
            Account::from_settings(settings(&pairs)),
            Err(MailError::Setting { key: "address", .. })
        ));
    }

    #[test]
    fn the_password_never_shows_in_debug() {
        let account = Account::from_settings(settings(&[
            ("JARVIS_SETTING_HOST", "imap.example"),
            ("JARVIS_SETTING_USERNAME", "ana"),
            ("JARVIS_SETTING_PASSWORD", "marker-7f3a"),
        ]))
        .unwrap()
        .unwrap();
        assert!(!format!("{account:?}").contains("marker-7f3a"));
    }
}
