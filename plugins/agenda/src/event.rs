//! The agenda's language: an event of a calendar, the event the user asks
//! to create, and the people it invites.

use jiff::{SignedDuration, Timestamp};

use crate::error::AgendaError;

/// The longest title an event may get from the model: it is said aloud by
/// its reminder.
pub const MAX_TITLE_CHARS: usize = 250;

/// The longest event the plugin creates: a week, longer than any meeting
/// and short enough that a date read wrongly (a year off) is refused.
const MAX_LENGTH: SignedDuration = SignedDuration::from_hours(7 * 24);

/// The most people one event invites.
pub(crate) const MAX_ATTENDEES: usize = 50;

/// Where an event lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum CalendarName {
    /// The plugin's own agenda: `.ics` files in its data folder.
    Local,
    /// The `CalDAV` calendar of the settings.
    CalDav,
}

impl CalendarName {
    /// The name the model reads.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::CalDav => "caldav",
        }
    }
}

/// One occurrence of an event, a repeating one expanded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Event {
    /// The event's `UID`, shared by every occurrence of a series.
    pub(crate) uid: String,
    /// Its title (`SUMMARY`), empty when it has none.
    pub(crate) title: String,
    /// When it starts.
    pub(crate) start: Timestamp,
    /// When it ends, never before it starts.
    pub(crate) end: Timestamp,
    /// A whole day or days, with no time.
    pub(crate) all_day: bool,
    /// Where it takes place (`LOCATION`).
    pub(crate) location: Option<String>,
    /// How long before it starts its own alarm (`VALARM` with a `TRIGGER`
    /// relative to the start) rings, when it has one.
    pub(crate) alarm: Option<SignedDuration>,
    /// The calendar it comes from.
    pub(crate) calendar: CalendarName,
}

/// An address an invitation goes to: one `@`, nothing that could end the
/// `mailto:` value or the line it is written on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Attendee(String);

impl Attendee {
    /// Checks `address`.
    ///
    /// # Errors
    ///
    /// [`AgendaError::Invalid`] when it is not one mail address.
    pub(crate) fn parse(address: &str) -> Result<Self, AgendaError> {
        let address = address.trim();
        let address = address
            .strip_prefix("mailto:")
            .unwrap_or(address)
            .to_owned();
        let parts: Vec<&str> = address.split('@').collect();
        let plain = address.chars().all(|c| {
            !c.is_whitespace() && !c.is_control() && !matches!(c, ',' | ';' | ':' | '"' | '<' | '>')
        });
        let ok = plain
            && parts.len() == 2
            && !parts[0].is_empty()
            && parts[1].contains('.')
            && !parts[1].starts_with('.')
            && !parts[1].ends_with('.');
        if ok {
            Ok(Self(address))
        } else {
            Err(AgendaError::Invalid(format!(
                "{address:?} is not one mail address"
            )))
        }
    }

    /// The address.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// The event the user asks to create, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NewEvent {
    title: String,
    start: Timestamp,
    end: Timestamp,
    location: Option<String>,
    description: Option<String>,
    attendees: Vec<Attendee>,
}

impl NewEvent {
    /// Checks an event: a title of 1 to [`MAX_TITLE_CHARS`] characters, an
    /// end after the start and at most a week later, at most
    /// [`MAX_ATTENDEES`] people, each once.
    ///
    /// # Errors
    ///
    /// [`AgendaError::Invalid`] naming what is wrong.
    pub(crate) fn new(
        title: &str,
        start: Timestamp,
        end: Timestamp,
        location: Option<String>,
        description: Option<String>,
        attendees: Vec<Attendee>,
    ) -> Result<Self, AgendaError> {
        let title = title.trim();
        let count = title.chars().count();
        if count == 0 || count > MAX_TITLE_CHARS {
            return Err(AgendaError::Invalid(format!(
                "the title must hold 1 to {MAX_TITLE_CHARS} characters"
            )));
        }
        if end <= start {
            return Err(AgendaError::Invalid(
                "the end must come after the start".into(),
            ));
        }
        if end.duration_since(start) > MAX_LENGTH {
            return Err(AgendaError::Invalid(
                "an event lasts at most a week: check the dates".into(),
            ));
        }
        if attendees.len() > MAX_ATTENDEES {
            return Err(AgendaError::Invalid(format!(
                "an event invites at most {MAX_ATTENDEES} people"
            )));
        }
        let mut seen = std::collections::HashSet::new();
        if let Some(twice) = attendees
            .iter()
            .find(|attendee| !seen.insert(attendee.as_str().to_lowercase()))
        {
            return Err(AgendaError::Invalid(format!(
                "{:?} is invited twice",
                twice.as_str()
            )));
        }
        let kept = |text: Option<String>| {
            text.map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty())
        };
        Ok(Self {
            title: title.to_owned(),
            start,
            end,
            location: kept(location),
            description: kept(description),
            attendees,
        })
    }

    /// Its title.
    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    /// When it starts.
    pub(crate) fn start(&self) -> Timestamp {
        self.start
    }

    /// When it ends.
    pub(crate) fn end(&self) -> Timestamp {
        self.end
    }

    /// Where it takes place.
    pub(crate) fn location(&self) -> Option<&str> {
        self.location.as_deref()
    }

    /// What it is about.
    pub(crate) fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// The people it invites.
    pub(crate) fn attendees(&self) -> &[Attendee] {
        &self.attendees
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn an_address_has_one_at_and_nothing_that_ends_a_line() {
        assert!(Attendee::parse("paul@example.com").is_ok());
        assert_eq!(
            Attendee::parse("mailto:paul@example.com").unwrap().as_str(),
            "paul@example.com"
        );
        for refused in [
            "paul",
            "paul@",
            "@example.com",
            "a@b@example.com",
            "paul@example",
            "paul@example.com\r\nATTENDEE:mailto:x@y.z",
            "paul@example.com;RSVP=TRUE",
            "paul@example.com,eve@example.com",
        ] {
            assert!(Attendee::parse(refused).is_err(), "{refused:?}");
        }
    }

    #[test]
    fn an_event_needs_a_title_an_end_after_its_start_and_one_week_at_most() {
        let start = at("2026-12-10T09:00:00Z");
        let ok =
            |end: &str, title: &str| NewEvent::new(title, start, at(end), None, None, Vec::new());
        assert!(ok("2026-12-10T10:00:00Z", "Réunion").is_ok());
        assert!(ok("2026-12-10T10:00:00Z", "  ").is_err());
        assert!(ok("2026-12-10T09:00:00Z", "Réunion").is_err());
        assert!(ok("2026-12-10T08:00:00Z", "Réunion").is_err());
        assert!(ok("2026-12-18T09:00:00Z", "Réunion").is_err());
        assert!(ok("2026-12-10T10:00:00Z", &"x".repeat(MAX_TITLE_CHARS + 1)).is_err());
    }

    #[test]
    fn one_person_is_invited_once() {
        let start = at("2026-12-10T09:00:00Z");
        let paul = || Attendee::parse("paul@example.com").unwrap();
        let shout = Attendee::parse("PAUL@example.com").unwrap();
        let twice = NewEvent::new(
            "Réunion",
            start,
            at("2026-12-10T10:00:00Z"),
            None,
            None,
            vec![paul(), shout],
        );
        assert!(twice.is_err());
    }
}
