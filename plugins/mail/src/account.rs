//! The mail account, from the plugin's settings: the core passes each one as
//! `JARVIS_SETTING_<KEY>`, the password from the system credential store.

use std::fmt;

use crate::error::MailError;

/// Implicit TLS IMAP's port (RFC 8314, section 7).
pub const DEFAULT_PORT: u16 = 993;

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
        let host = host.trim().to_owned();
        if host
            .chars()
            .any(|c| c.is_whitespace() || c == '/' || c == ':')
        {
            return Err(MailError::Setting {
                key: "host",
                reason: "a host name holds no space, slash or colon",
            });
        }
        let port = match read("JARVIS_SETTING_PORT") {
            None => DEFAULT_PORT,
            Some(port) => port
                .trim()
                .parse::<u16>()
                .ok()
                .filter(|port| *port != 0)
                .ok_or(MailError::Setting {
                    key: "port",
                    reason: "a port is a whole number from 1 to 65535",
                })?,
        };
        Ok(Some(Self {
            host,
            port,
            username: username.trim().to_owned(),
            password: Password(password),
        }))
    }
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
