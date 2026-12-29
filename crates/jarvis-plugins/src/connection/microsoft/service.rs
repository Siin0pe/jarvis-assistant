//! Which Outlook service a Microsoft Graph connection reaches, told by its
//! catalogue address (ADR-0189).

use jarvis_protocol::ConnectionUrl;
use jarvis_protocol::connection::outlook::{CALENDAR_URL, MAILBOX_URL};

/// The Outlook mailbox or calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Service {
    Mailbox,
    Calendar,
}

impl Service {
    /// The Outlook service at `url`, if it is one.
    pub(super) fn from_url(url: &ConnectionUrl) -> Option<Self> {
        match url.as_str() {
            MAILBOX_URL => Some(Self::Mailbox),
            CALENDAR_URL => Some(Self::Calendar),
            _ => None,
        }
    }

    /// The delegated Graph scopes asked when signing in to this service. A
    /// mailbox sign-in kept without one of them is not used (`tokens`).
    pub(super) const fn scopes(self) -> &'static [&'static str] {
        match self {
            Self::Mailbox => &["offline_access", "User.Read", "Mail.ReadWrite", "Mail.Send"],
            Self::Calendar => &["offline_access", "User.Read", "Calendars.ReadWrite"],
        }
    }

    /// The prefix of the short session ids given to the model for this
    /// service's objects.
    pub(super) const fn id_prefix(self) -> char {
        match self {
            Self::Mailbox => 'm',
            Self::Calendar => 'e',
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mailbox_and_calendar_are_distinguished_by_url_and_keep_separate_scopes() {
        let mail = ConnectionUrl::parse(MAILBOX_URL).unwrap();
        let cal = ConnectionUrl::parse(CALENDAR_URL).unwrap();
        let other = ConnectionUrl::parse("https://graph.microsoft.com/v1.0/me/drive").unwrap();

        assert_eq!(Service::from_url(&mail), Some(Service::Mailbox));
        assert_eq!(Service::from_url(&cal), Some(Service::Calendar));
        assert_eq!(Service::from_url(&other), None);

        assert!(Service::Mailbox.scopes().contains(&"Mail.ReadWrite"));
        assert!(!Service::Mailbox.scopes().contains(&"Calendars.ReadWrite"));
        assert!(Service::Calendar.scopes().contains(&"Calendars.ReadWrite"));
        assert!(!Service::Calendar.scopes().contains(&"Mail.ReadWrite"));
        assert!(Service::Mailbox.scopes().contains(&"Mail.Send"));
        assert!(!Service::Calendar.scopes().contains(&"Mail.Send"));
        assert_ne!(Service::Mailbox.id_prefix(), Service::Calendar.id_prefix());
    }
}
