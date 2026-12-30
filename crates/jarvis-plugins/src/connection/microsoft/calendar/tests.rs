use jarvis_protocol::connection::outlook::CALENDAR_OFFERED;

use super::*;

#[test]
fn the_tools_are_those_offered_and_their_arguments_are_strict() {
    let names: Vec<String> = specs().into_iter().map(|spec| spec.name).collect();
    assert_eq!(names, CALENDAR_OFFERED);
    assert!(arguments::<List>(&json!({ "calendarId": "primary" })).is_err());
    assert!(arguments::<Read>(&json!({ "eventId": "e1", "raw": true })).is_err());
    assert!(
        arguments::<Create>(&json!({
            "subject": "s",
            "start": "2026-12-30T10:00:00Z",
            "end": "2026-12-30T11:00:00Z",
            "delete": true
        }))
        .is_err()
    );
    assert!(arguments::<Update>(&json!({ "eventId": "e1", "cancel": true })).is_err());
}

#[test]
fn a_range_checks_order_and_defaults_to_seven_days() {
    let zone = TimeZone::fixed(jiff::tz::offset(1));
    let range = |start, end| super::range(start, end, &zone);
    let (from, to) = range(Some("2026-12-30T10:00:00+01:00"), None).unwrap();
    let local = range(Some("2026-12-30T10:00:00"), None).unwrap();
    assert_eq!(local, (from, to));
    assert!(range(Some("2026-12-30"), None).is_err());
    assert_eq!(query_time(from), "2026-12-30T09:00:00Z");
    assert_eq!(query_time(to), "2027-01-06T09:00:00Z");
    assert_eq!(
        graph_time(from),
        GraphDateTime {
            date_time: "2026-12-30T09:00:00".to_owned(),
            time_zone: "UTC",
        }
    );
    assert!(range(None, Some("2026-12-30T10:00:00Z")).is_err());
    let reversed = range(Some("2026-12-30T11:00:00Z"), Some("2026-12-30T10:00:00Z"));
    assert!(reversed.is_err());
    let equal = range(Some("2026-12-30T10:00:00Z"), Some("2026-12-30T10:00:00Z"));
    assert!(equal.is_err());
    let bad = range(Some("not-a-date"), None).unwrap_err();
    assert!(!bad.contains("not-a-date"), "{bad}");
}

#[test]
fn times_are_said_in_the_users_zone_and_an_all_day_event_as_days() {
    let zone = TimeZone::fixed(jiff::tz::offset(1));
    let at = |time: &str| json!({ "dateTime": time, "timeZone": "UTC" });
    let timed = json!({
        "start": at("2026-12-30T09:00:00.0000000"),
        "end": at("2026-12-30T10:00:00.0000000"),
    });
    let (start, end) = times(&timed, &zone);
    assert_eq!(start, json!("2026-12-30T10:00:00+01:00"));
    assert_eq!(end, json!("2026-12-30T11:00:00+01:00"));
    let day_off = json!({
        "isAllDay": true,
        "start": at("2026-12-29T23:00:00"),
        "end": at("2026-12-30T23:00:00"),
    });
    let days = (json!("2026-12-30"), json!("2026-12-30"));
    assert_eq!(times(&day_off, &zone), days);
    let far_east = TimeZone::fixed(jiff::tz::offset(13));
    let converted = json!({
        "isAllDay": true,
        "start": at("2026-12-29T11:00:00"),
        "end": at("2026-12-30T11:00:00"),
    });
    assert_eq!(times(&converted, &far_east), days);
    let as_written = json!({
        "isAllDay": true,
        "start": at("2026-12-30T00:00:00"),
        "end": at("2026-12-31T00:00:00"),
    });
    assert_eq!(times(&as_written, &far_east), days);
    let named = card_name("Point\u{202e}\nbudget", None).unwrap();
    assert!(!named.contains(['\u{202e}', '\n']), "{named}");
}

#[test]
fn a_change_with_no_clear_answer_asks_to_look_before_retrying() {
    let lost = said_of_change(&GraphError::NoAnswer);
    assert!(lost.contains("may have been made"), "{lost}");
    let refused = said_of_change(&GraphError::Status(reqwest::StatusCode::BAD_REQUEST));
    assert!(refused.contains("status 400"), "{refused}");
}

#[test]
fn an_attendee_is_one_address_and_a_refusal_never_quotes_it() {
    for one in ["alex@example.com", "Alex <alex@example.com>"] {
        assert!(attendees(&[one.to_owned()]).is_ok(), "{one}");
    }
    for wrong in ["Alex", "a@example.com, b@example.com"] {
        let refusal = attendees(&[wrong.to_owned()]).err().unwrap();
        assert!(!refusal.contains(wrong), "{refusal}");
    }
}
