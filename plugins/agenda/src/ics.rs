//! iCalendar (RFC 5545) through `ical-rs`: the occurrences a calendar holds
//! over a window, a repeating event expanded and each time placed on its
//! zone, and the calendar of one event the plugin creates.

use std::borrow::Cow;
use std::collections::HashSet;

use ical::builder::IcalPropBuilder;
use ical::component::{IcalComponent, IcalComponentKind};
use ical::ical::Ical;
use ical::param::IcalParam;
use ical::prop::IcalProp;
use ical::prop::attendee::ATTENDEE;
use ical::prop::description::DESCRIPTION;
use ical::prop::dtend::DTEND;
use ical::prop::dtstamp::DTSTAMP;
use ical::prop::dtstart::DTSTART;
use ical::prop::location::LOCATION;
use ical::prop::organizer::ORGANIZER;
use ical::prop::prodid::PRODID;
use ical::prop::summary::SUMMARY;
use ical::prop::uid::UID;
use ical::recur::instant::{IcalRecurInstant, IcalRecurTimeline};
use ical::tree::cst::IcalCst;
use ical::tree::error::IcalParseError;
use ical::tz::IcalTz;
use ical::tzdb;
use ical::value::IcalValue;
use ical::value::cal_address::IcalCalAddress;
use ical::value::datetime::IcalDateTime;
use ical::value::text::IcalText;
use ical::version::IcalVersion;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use crate::error::AgendaError;
use crate::event::{Attendee, CalendarName, Event, NewEvent};

/// The most occurrences one series yields in a window: a rule every minute
/// over a month would otherwise fill the answer.
const MAX_PER_SERIES: usize = 500;

/// The product that writes the plugin's events (RFC 5545 3.7.3).
const PRODUCT: &str = "-//Jarvis//Agenda//EN";

/// What [`occurrences`] reads: a calendar's text and where it comes from.
pub(crate) struct Source<'a> {
    /// The calendar's text, one `VCALENDAR` or several.
    pub(crate) text: &'a str,
    /// The name an error gives it: a file, or the server.
    pub(crate) name: &'a str,
    /// The calendar it belongs to.
    pub(crate) calendar: CalendarName,
}

/// The occurrences of the events of `source` that overlap `[from, until)`,
/// a time written with no zone read on `zone`.
///
/// # Errors
///
/// [`AgendaError::Unreadable`] when the text is not iCalendar.
pub(crate) fn occurrences(
    source: &Source<'_>,
    from: Timestamp,
    until: Timestamp,
    zone: &TimeZone,
) -> Result<Vec<Event>, AgendaError> {
    let through = until
        .to_zoned_datetime(TimeZone::UTC)
        .year()
        .saturating_add(1);
    let mut events = Vec::new();
    for calendar in IcalCst::parse_many(source.text) {
        let calendar = calendar.map_err(|error| AgendaError::Unreadable {
            source_name: source.name.to_owned(),
            reason: what_failed(&error).to_owned(),
        })?;
        let mut ical = calendar.decode();
        let mut zones = tzdb::zones(&ical.components, i32::from(through));
        if let Some(named) = IcalTz::x_wr_timezone(&ical).map(str::to_owned)
            && let Some(found) = tzdb::zone(&named, i32::from(through))
        {
            zones.push(found);
            IcalTz::apply_x_wr_timezone(&mut ical, &zones);
        }
        read_events(
            &ical,
            &zones,
            source.calendar,
            (from, until),
            zone,
            &mut events,
        );
    }
    events.sort_by_key(|event| (event.start, event.end));
    Ok(events)
}

/// How many events (`VEVENT`, a series counted once per component) the
/// calendars of `source` hold.
///
/// # Errors
///
/// [`AgendaError::Unreadable`] when the text is not iCalendar.
pub(crate) fn count_events(source: &Source<'_>) -> Result<usize, AgendaError> {
    let mut count = 0;
    for calendar in IcalCst::parse_many(source.text) {
        let calendar = calendar.map_err(|error| AgendaError::Unreadable {
            source_name: source.name.to_owned(),
            reason: what_failed(&error).to_owned(),
        })?;
        let ical = calendar.decode();
        count += ical
            .components
            .iter()
            .filter(|component| is(component, "VEVENT"))
            .count();
    }
    Ok(count)
}

/// What a parse error says is wrong, without the text it quotes: a
/// calendar holds the user's own words, and an error goes to the model and
/// the log.
fn what_failed(error: &IcalParseError) -> &'static str {
    match error {
        IcalParseError::MissingCrlf(_) => "a line has no line separator",
        IcalParseError::MissingPropertyColon(_) => "a content line has no value separator",
        IcalParseError::NonUtf8Header(_) => "a content line's name is not UTF-8",
        IcalParseError::ExpectedBegin(_) => "it does not open with BEGIN:VCALENDAR",
        IcalParseError::MissingEnd(_) => "a component has no END line",
        IcalParseError::TooDeep(_) => "components are nested too deep",
    }
}

/// Pushes the occurrences of each series of `ical` to `events`.
fn read_events(
    ical: &Ical<'_>,
    zones: &[IcalTz],
    calendar: CalendarName,
    (from, until): (Timestamp, Timestamp),
    zone: &TimeZone,
    events: &mut Vec<Event>,
) {
    let mut series = HashSet::new();
    let events_of = || ical.components.iter().filter(|c| is(c, "VEVENT"));
    for component in events_of() {
        let uid = text_of(component, "UID");
        let (timeline, component) = match &uid {
            // A series is read once, with the components that move one of
            // its occurrences (a `RECURRENCE-ID`), from its own component.
            Some(uid) => {
                if !series.insert(uid.clone()) {
                    continue;
                }
                let main = events_of()
                    .find(|c| {
                        text_of(c, "UID").as_ref() == Some(uid)
                            && prop(c, "RECURRENCE-ID").is_none()
                    })
                    .unwrap_or(component);
                (
                    IcalRecurTimeline::of_uid(&ical.components, uid, zones),
                    main,
                )
            }
            None => (IcalRecurTimeline::of_component(component, zones), component),
        };
        let title = text_of(component, "SUMMARY").unwrap_or_default();
        let location = text_of(component, "LOCATION").filter(|text| !text.trim().is_empty());
        let alarm = alarm_of(component);
        let walk = timeline
            .expand(from.as_second(), until.as_second())
            .take(MAX_PER_SERIES);
        for instant in walk {
            let Some((start, end)) = placed(&instant, zone) else {
                continue;
            };
            events.push(Event {
                uid: uid.clone().unwrap_or_default(),
                title: title.clone(),
                start,
                end,
                all_day: instant.date,
                location: location.clone(),
                alarm,
                calendar,
            });
        }
    }
}

/// The instants of `instant`; one written with no zone, or a whole day,
/// is read on `zone`, as a calendar application reads it.
fn placed(instant: &IcalRecurInstant, zone: &TimeZone) -> Option<(Timestamp, Timestamp)> {
    let on = |seconds: i64| -> Option<Timestamp> {
        let at = Timestamp::from_second(seconds).ok()?;
        if instant.floating || instant.date {
            let civil = at.to_zoned_datetime(TimeZone::UTC).datetime();
            civil
                .to_zoned_datetime(zone.clone())
                .ok()
                .map(|zoned| zoned.timestamp())
        } else {
            Some(at)
        }
    };
    Some((on(instant.start)?, on(instant.end)?))
}

/// Whether `component` is named `name`.
fn is(component: &IcalComponent<'_>, name: &str) -> bool {
    component.name.eq_ignore_ascii_case(name)
}

/// The first property named `name` of `component`.
fn prop<'c, 'a>(component: &'c IcalComponent<'a>, name: &str) -> Option<&'c IcalProp<'a>> {
    component
        .props
        .iter()
        .find(|prop| prop.name.eq_ignore_ascii_case(name))
}

/// The text of the property `name`, when it is a text.
fn text_of(component: &IcalComponent<'_>, name: &str) -> Option<String> {
    match &prop(component, name)?.value {
        IcalValue::Text(IcalText(text)) => Some(text.clone().into_owned()),
        _ => None,
    }
}

/// How long before the start the event's own alarm rings: the first
/// `VALARM` whose `TRIGGER` is a duration from the start (RFC 5545
/// 3.8.6.3). An alarm at a fixed time, or after the end, is not one the
/// plugin rings early.
fn alarm_of(component: &IcalComponent<'_>) -> Option<SignedDuration> {
    component
        .components
        .iter()
        .filter(|alarm| is(alarm, "VALARM"))
        .find_map(|alarm| {
            let trigger = prop(alarm, "TRIGGER")?;
            let from_end = trigger.params.iter().any(
                |param| matches!(param, IcalParam::Related(to) if to.eq_ignore_ascii_case("END")),
            );
            if from_end {
                return None;
            }
            let IcalValue::Duration(duration) = &trigger.value else {
                return None;
            };
            let before = -duration.seconds()?;
            (before >= 0).then(|| SignedDuration::from_secs(before))
        })
}

/// `at` as an iCalendar UTC date and time, `20261210T090000Z`.
fn utc(at: Timestamp) -> String {
    at.to_zoned_datetime(TimeZone::UTC)
        .strftime("%Y%m%dT%H%M%SZ")
        .to_string()
}

/// One property built through the standard's spec, or why not.
fn built<'a, L: ical::prop::spec::IcalPropSpec>(
    params: Vec<IcalParam<'a>>,
    value: IcalValue<'a>,
) -> Result<IcalProp<'a>, AgendaError> {
    let mut builder = IcalPropBuilder::<L>::new(IcalVersion::V2_0);
    for param in params {
        builder = builder.param(param);
    }
    builder.build(value).map_err(|problems| {
        AgendaError::Invalid(format!("the event cannot be written: {problems:?}"))
    })
}

fn text(value: &str) -> IcalValue<'_> {
    IcalValue::Text(IcalText(Cow::Borrowed(value)))
}

fn mailto(address: &str) -> IcalValue<'static> {
    IcalValue::CalAddress(IcalCalAddress(Cow::Owned(format!("mailto:{address}"))))
}

/// The calendar of the event `new`, with the `UID` `uid`, stamped `now`.
/// With people invited, the user's own address `organizer` is its
/// `ORGANIZER`, and each person an `ATTENDEE` asked to answer (RFC 5545
/// 3.8.4.1, 3.8.4.3): a `CalDAV` server that schedules (RFC 6638) sends the
/// invitations.
///
/// # Errors
///
/// [`AgendaError::Invalid`] when a value cannot be written.
pub(crate) fn calendar_of(
    new: &NewEvent,
    uid: &str,
    organizer: Option<&Attendee>,
    now: Timestamp,
) -> Result<String, AgendaError> {
    let stamp = utc(now);
    let start = utc(new.start());
    let end = utc(new.end());
    let datetime = |value: &str| IcalValue::DateTime(IcalDateTime(Cow::Owned(value.to_owned())));
    let mut props = vec![
        built::<UID>(Vec::new(), text(uid))?,
        built::<DTSTAMP>(Vec::new(), datetime(&stamp))?,
        built::<DTSTART>(Vec::new(), datetime(&start))?,
        built::<DTEND>(Vec::new(), datetime(&end))?,
        built::<SUMMARY>(Vec::new(), text(new.title()))?,
    ];
    if let Some(location) = new.location() {
        props.push(built::<LOCATION>(Vec::new(), text(location))?);
    }
    if let Some(description) = new.description() {
        props.push(built::<DESCRIPTION>(Vec::new(), text(description))?);
    }
    if !new.attendees().is_empty() {
        let Some(organizer) = organizer else {
            return Err(AgendaError::NoInvitations(
                "an invitation needs the user's own address as organizer: the user enters it in Réglages, « Fonctions », Agenda",
            ));
        };
        props.push(built::<ORGANIZER>(Vec::new(), mailto(organizer.as_str()))?);
        for attendee in new.attendees() {
            let params = vec![
                IcalParam::Role(Cow::Borrowed("REQ-PARTICIPANT")),
                IcalParam::PartStat(Cow::Borrowed("NEEDS-ACTION")),
                IcalParam::Rsvp(Cow::Borrowed("TRUE")),
            ];
            props.push(built::<ATTENDEE>(params, mailto(attendee.as_str()))?);
        }
    }
    let ical = Ical {
        version: IcalVersion::V2_0,
        props: vec![built::<PRODID>(Vec::new(), text(PRODUCT))?],
        components: vec![IcalComponent {
            name: IcalComponentKind::VEvent.into(),
            props,
            components: Vec::new(),
        }],
    };
    let valid = ical.validate().map_err(|problems| {
        AgendaError::Invalid(format!("the event cannot be written: {problems:?}"))
    })?;
    Ok(IcalCst::from(valid).to_string())
}

#[cfg(test)]
mod tests;
