//! The settings the user enters in Réglages, « Fonctions », Agenda, as the
//! plugin host gives them to the server: `JARVIS_SETTING_<KEY>`, the
//! password among them, read from the system credential store by Jarvis.
//! Never logged, never in an answer.

use std::fmt;

use jiff::SignedDuration;
use url::{Host, Url};

use crate::error::AgendaError;
use crate::event::Attendee;

/// `caldav_url`: the address of the `CalDAV` calendar collection.
pub(crate) const URL: &str = "JARVIS_SETTING_CALDAV_URL";
/// `caldav_username`.
pub(crate) const USERNAME: &str = "JARVIS_SETTING_CALDAV_USERNAME";
/// `caldav_password`, a secret.
pub(crate) const PASSWORD: &str = "JARVIS_SETTING_CALDAV_PASSWORD";
/// `email`: the user's own address, the organizer of an invitation.
pub(crate) const EMAIL: &str = "JARVIS_SETTING_EMAIL";
/// `reminder_minutes`: how long before an event with no alarm of its own
/// it is said aloud; 0 says none.
pub(crate) const REMINDER_MINUTES: &str = "JARVIS_SETTING_REMINDER_MINUTES";

/// How long before an event with no alarm of its own it is said aloud when
/// the setting is missing: 15 minutes, Outlook's default reminder;
/// proposed. The manifest's default is the same.
pub(crate) const DEFAULT_REMINDER_MINUTES: i64 = 15;

/// The longest lead a reminder takes: a day.
const MAX_REMINDER_MINUTES: i64 = 24 * 60;

/// A `CalDAV` password: kept out of every `Debug` and every message.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Password(String);

impl Password {
    /// The password, for the request's `Authorization` header only.
    pub(crate) fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Password(..)")
    }
}

/// The `CalDAV` account of the settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CalDavAccount {
    /// The calendar collection, ending with `/`.
    pub(crate) url: Url,
    /// The user name.
    pub(crate) username: String,
    /// The password.
    pub(crate) password: Password,
}

/// Where the `CalDAV` calendar stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CalDavSetting {
    /// None is set.
    None,
    /// Set and usable.
    Ready(CalDavAccount),
    /// Set in part or wrongly: a `CalDAV` call says why.
    Broken {
        /// The setting at fault.
        key: &'static str,
        /// Why.
        reason: String,
    },
}

/// Every setting of the plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Settings {
    /// The `CalDAV` calendar.
    pub(crate) caldav: CalDavSetting,
    /// The user's own address, the organizer of an invitation.
    pub(crate) organizer: Option<Attendee>,
    /// How long before an event with no alarm of its own it is said
    /// aloud; `None` says nothing.
    pub(crate) reminder: Option<SignedDuration>,
}

impl Settings {
    /// No `CalDAV` calendar, no address, the default reminder.
    #[cfg(test)]
    pub(crate) fn local_only() -> Self {
        Self {
            caldav: CalDavSetting::None,
            organizer: None,
            reminder: Some(SignedDuration::from_mins(DEFAULT_REMINDER_MINUTES)),
        }
    }

    /// The settings `lookup` gives, by environment variable. An address
    /// or a lead that cannot be used refuses the start, so the user sees
    /// it in « Fonctions »; a `CalDAV` calendar set in part is reported by
    /// the `CalDAV` calls, and the local agenda keeps working.
    ///
    /// # Errors
    ///
    /// [`AgendaError::Setting`] for an address or a lead it cannot use.
    pub(crate) fn read(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, AgendaError> {
        let value = |name: &str| {
            lookup(name)
                .map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty())
        };
        let organizer = value(EMAIL)
            .map(|address| {
                Attendee::parse(&address).map_err(|_refused| AgendaError::Setting {
                    key: "email",
                    reason: "it is not one mail address".to_owned(),
                })
            })
            .transpose()?;
        let minutes = match value(REMINDER_MINUTES) {
            None => DEFAULT_REMINDER_MINUTES,
            Some(text) => text
                .parse::<i64>()
                .ok()
                .filter(|minutes| (0..=MAX_REMINDER_MINUTES).contains(minutes))
                .ok_or_else(|| AgendaError::Setting {
                    key: "reminder_minutes",
                    reason: format!(
                        "it takes a number of minutes from 0 to {MAX_REMINDER_MINUTES}"
                    ),
                })?,
        };
        let reminder = (minutes > 0).then(|| SignedDuration::from_mins(minutes));
        let caldav = caldav(value(URL), value(USERNAME), lookup(PASSWORD));
        Ok(Self {
            caldav,
            organizer,
            reminder,
        })
    }
}

/// The `CalDAV` calendar of three settings: none, all three, or why not.
fn caldav(
    url: Option<String>,
    username: Option<String>,
    password: Option<String>,
) -> CalDavSetting {
    let password = password.filter(|password| !password.is_empty());
    let (url, username, password) = match (url, username, password) {
        (None, None, None) => return CalDavSetting::None,
        (Some(url), Some(username), Some(password)) => (url, username, password),
        (None, _, _) => return broken("caldav_url", "it is missing"),
        (_, None, _) => return broken("caldav_username", "it is missing"),
        (_, _, None) => return broken("caldav_password", "it is missing"),
    };
    let Ok(mut url) = Url::parse(&url) else {
        return broken(
            "caldav_url",
            "it is not an address like https://example.com/calendars/me/home/",
        );
    };
    let loopback = match url.host() {
        Some(Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    };
    // The password goes in every request: never in clear over a network.
    let secure = url.scheme() == "https" || (url.scheme() == "http" && loopback);
    if !secure {
        return broken(
            "caldav_url",
            "it must start with https://, as the password travels with each request",
        );
    }
    if !url.username().is_empty() || url.password().is_some() {
        return broken(
            "caldav_url",
            "it holds a user name or a password: they go in their own settings",
        );
    }
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    url.set_query(None);
    url.set_fragment(None);
    CalDavSetting::Ready(CalDavAccount {
        url,
        username,
        password: Password(password),
    })
}

fn broken(key: &'static str, reason: &str) -> CalDavSetting {
    CalDavSetting::Broken {
        key,
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn read(pairs: &[(&str, &str)]) -> Result<Settings, AgendaError> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        Settings::read(|name| map.get(name).cloned())
    }

    #[test]
    fn no_setting_is_the_local_agenda_with_the_default_reminder() {
        assert_eq!(read(&[]).unwrap(), Settings::local_only());
    }

    #[test]
    fn a_calendar_needs_its_three_settings_and_https() {
        let full = |url: &str| {
            read(&[(URL, url), (USERNAME, "me"), (PASSWORD, "hunter2")])
                .unwrap()
                .caldav
        };
        let CalDavSetting::Ready(account) = full("https://dav.example/cal") else {
            panic!("not ready");
        };
        assert_eq!(account.url.as_str(), "https://dav.example/cal/");
        assert!(matches!(
            full("http://dav.example/cal/"),
            CalDavSetting::Broken { .. }
        ));
        assert!(matches!(
            full("http://127.0.0.1:5232/me/cal/"),
            CalDavSetting::Ready(_)
        ));
        assert!(matches!(
            full("https://me:pw@dav.example/"),
            CalDavSetting::Broken { .. }
        ));
        let missing = read(&[(URL, "https://dav.example/"), (USERNAME, "me")]).unwrap();
        assert_eq!(
            missing.caldav,
            CalDavSetting::Broken {
                key: "caldav_password",
                reason: "it is missing".to_owned()
            }
        );
    }

    #[test]
    fn the_password_never_shows_in_debug() {
        let settings = read(&[
            (URL, "https://dav.example/"),
            (USERNAME, "me"),
            (PASSWORD, "hunter2"),
        ])
        .unwrap();
        assert!(!format!("{settings:?}").contains("hunter2"));
    }

    #[test]
    fn a_wrong_address_or_lead_refuses_the_start_and_zero_says_nothing() {
        assert!(read(&[(EMAIL, "not an address")]).is_err());
        assert!(read(&[(REMINDER_MINUTES, "-5")]).is_err());
        assert!(read(&[(REMINDER_MINUTES, "soon")]).is_err());
        assert_eq!(read(&[(REMINDER_MINUTES, "0")]).unwrap().reminder, None);
    }
}
