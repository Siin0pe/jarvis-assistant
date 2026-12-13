//! The agenda server with its local agenda only: an event created, listed,
//! said aloud before it starts, and a calendar file imported as a copy.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/agenda.rs"]
mod support;

use jarvis_protocol::PluginNoticeMessage;
use serde_json::json;
use support::{Agenda, PLUGIN, WAIT, in_minutes};
use tokio::time::timeout;

#[tokio::test]
async fn an_event_is_created_listed_and_said_aloud_before_it_starts() {
    let data = tempfile::tempdir().expect("a data folder");
    let mut agenda = Agenda::start(data.path(), &[]).await;

    let (created, ok) = agenda
        .call(
            "agenda.create",
            json!({ "title": "Revue budget", "start": in_minutes(5), "minutes": 30, "timeZone": "UTC" }),
        )
        .await;
    assert!(ok, "{created}");
    assert!(created.contains("local calendar"), "{created}");

    // Within the default lead of 15 minutes: said at once.
    let (_, shown) = timeout(WAIT, agenda.notices.recv())
        .await
        .expect("a notice arrived")
        .expect("a notice");
    let PluginNoticeMessage::Show(notice) = shown else {
        panic!("no notice: {shown:?}");
    };
    assert!(notice.spoken);
    assert!(
        notice.text.fr.ends_with(": Revue budget."),
        "{}",
        notice.text.fr
    );
    assert!(
        notice.text.en.ends_with(": Revue budget."),
        "{}",
        notice.text.en
    );

    let (listed, ok) = agenda
        .call(
            "agenda.list",
            json!({ "from": in_minutes(-60), "to": in_minutes(24 * 60), "timeZone": "UTC" }),
        )
        .await;
    assert!(ok, "{listed}");
    assert!(listed.contains("Revue budget"), "{listed}");

    // One file per event, in the plugin's own folder.
    let folder = data
        .path()
        .join("plugin-data")
        .join(PLUGIN)
        .join("calendar");
    let files: Vec<_> = std::fs::read_dir(&folder)
        .expect("the calendar folder")
        .collect();
    assert_eq!(files.len(), 1);
}

#[tokio::test]
async fn people_are_never_invited_from_the_local_agenda() {
    let data = tempfile::tempdir().expect("a data folder");
    let agenda = Agenda::start(data.path(), &[]).await;
    let (refused, ok) = agenda
        .call(
            "agenda.create",
            json!({
                "title": "Point",
                "start": in_minutes(120),
                "timeZone": "UTC",
                "attendees": ["paul@example.org"]
            }),
        )
        .await;
    assert!(!ok, "{refused}");
    assert!(refused.contains("CalDAV"), "{refused}");
    assert!(
        !data
            .path()
            .join("plugin-data")
            .join(PLUGIN)
            .join("calendar")
            .exists()
            || std::fs::read_dir(
                data.path()
                    .join("plugin-data")
                    .join(PLUGIN)
                    .join("calendar")
            )
            .expect("the folder")
            .next()
            .is_none()
    );
}

#[tokio::test]
async fn a_calendar_file_is_imported_as_a_copy_and_its_events_listed() {
    let data = tempfile::tempdir().expect("a data folder");
    let outside = tempfile::tempdir().expect("a user folder");
    let file = outside.path().join("conference.ics");
    let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\nBEGIN:VEVENT\r\nUID:conf-1@test\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:20270115T090000Z\r\nDTEND:20270115T170000Z\r\nSUMMARY:Conférence Rust\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    std::fs::write(&file, text).expect("the file");
    let agenda = Agenda::start(data.path(), &[]).await;

    let (imported, ok) = agenda
        .call("agenda.import", json!({ "path": file.to_string_lossy() }))
        .await;
    assert!(ok, "{imported}");
    assert!(imported.contains("Imported 1 event"), "{imported}");
    assert_eq!(std::fs::read_to_string(&file).expect("the file"), text);

    let (listed, ok) = agenda
        .call(
            "agenda.list",
            json!({ "from": "2027-01-15T00:00", "to": "2027-01-16T00:00", "timeZone": "UTC" }),
        )
        .await;
    assert!(ok, "{listed}");
    assert!(
        listed.contains("2027-01-15 09:00–17:00 Conférence Rust"),
        "{listed}"
    );

    let (slots, ok) = agenda
        .call(
            "agenda.free_slots",
            json!({ "from": "2027-01-15T00:00", "to": "2027-01-16T00:00", "minutes": 30, "timeZone": "UTC", "dayStart": "08:00", "dayEnd": "18:00" }),
        )
        .await;
    assert!(ok, "{slots}");
    assert!(slots.contains("2027-01-15 08:00 to 09:00"), "{slots}");
    assert!(slots.contains("2027-01-15 17:00 to 18:00"), "{slots}");
}

#[tokio::test]
async fn a_text_that_is_not_a_calendar_is_refused_without_its_content() {
    let data = tempfile::tempdir().expect("a data folder");
    let outside = tempfile::tempdir().expect("a user folder");
    let file = outside.path().join("notes.ics");
    std::fs::write(&file, "secret meeting notes").expect("the file");
    let agenda = Agenda::start(data.path(), &[]).await;
    let (refused, ok) = agenda
        .call("agenda.import", json!({ "path": file.to_string_lossy() }))
        .await;
    assert!(!ok, "{refused}");
    assert!(!refused.contains("secret"), "{refused}");
}
