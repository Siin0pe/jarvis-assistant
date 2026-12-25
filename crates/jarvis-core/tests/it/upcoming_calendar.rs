//! Calendar upcoming integration tests (JAR-633, ADR-0151): every permission
//! case, every ticket scenario, concurrency races, refresh triggers and no
//! event title in logs.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "upcoming_calendar/harness.rs"]
mod harness;
use crate::support::logs;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use harness::{
    CalendarControl, CalendarSession, HOUR_MS, NOW_MS, Setup, calendar_connection, item, settle,
    whole_rule,
};
use jarvis_core::{ToolExecutor, UPCOMING_REFRESH_EVERY};
use jarvis_protocol::{
    CoreSettings, Decision, Event, PermissionRule, ToolCall, ToolCallId, ToolOutcome, ToolResult,
    UpcomingItem,
};
use logs::Captured;
use serde_json::json;

#[tokio::test]
async fn calendar_set_to_always_is_read_and_shown() {
    let mut s = Setup::new(
        vec![whole_rule("list_events", Decision::Allow)],
        true,
        false,
    );
    let event = item(NOW_MS + HOUR_MS, "Point produit");
    s.calendar.set_next(Some(event.clone()));
    s.start_all().await;
    s.wait_connected().await;

    assert_eq!(s.wait_upcoming().await, Some(event));
    assert_eq!(s.calendar.reads(), 1);
    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);
    s.shutdown().await;
}

#[tokio::test]
async fn calendar_left_to_its_default_is_not_read_and_opens_no_card() {
    let mut s = Setup::new(Vec::new(), true, false);
    s.calendar
        .set_next(Some(item(NOW_MS + HOUR_MS, "Dentiste")));
    s.start_all().await;
    s.wait_connected().await;
    settle().await;

    assert_eq!(s.calendar.reads(), 0);
    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);

    // Reminders still show when calendar is not permitted.
    let reminder = item(NOW_MS + 2 * HOUR_MS, "Appeler Alex");
    s.push_reminder(Some(reminder.clone())).await;
    assert_eq!(s.wait_upcoming().await, Some(reminder));
    assert_eq!(s.calendar.reads(), 0);
    s.shutdown().await;
}

#[tokio::test]
async fn calendar_set_to_ask_is_not_read_and_opens_no_card() {
    let mut s = Setup::new(vec![whole_rule("list_events", Decision::Ask)], true, false);
    s.calendar
        .set_next(Some(item(NOW_MS + HOUR_MS, "Dentiste")));
    s.start_all().await;
    s.wait_connected().await;
    settle().await;

    assert_eq!(s.calendar.reads(), 0);
    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);
    s.shutdown().await;
}

#[tokio::test]
async fn calendar_set_to_never_is_not_read() {
    let mut s = Setup::new(vec![whole_rule("list_events", Decision::Deny)], true, false);
    s.calendar
        .set_next(Some(item(NOW_MS + HOUR_MS, "Dentiste")));
    s.start_all().await;
    s.wait_connected().await;
    settle().await;

    assert_eq!(s.calendar.reads(), 0);
    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);
    s.shutdown().await;
}

#[tokio::test]
async fn calendar_allowed_by_an_argument_rule_only_is_not_read() {
    let argument_only = PermissionRule {
        tool: "list_events".to_owned(),
        argument: Some("/orderBy".to_owned()),
        pattern: Some("startTime".to_owned()),
        effect: Decision::Allow,
    };
    let mut s = Setup::new(vec![argument_only], true, false);
    s.calendar
        .set_next(Some(item(NOW_MS + HOUR_MS, "Dentiste")));
    s.start_all().await;
    s.wait_connected().await;
    settle().await;

    assert_eq!(s.calendar.reads(), 0);
    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);
    s.shutdown().await;
}

#[tokio::test]
async fn calendar_with_no_known_right_is_not_read() {
    // Even with a whole-tool `allow` rule, a session attached without any
    // registered policy in the gate has no known right and must not be read.
    let mut s = Setup::new(
        vec![whole_rule("list_events", Decision::Allow)],
        false,
        false,
    );
    let direct_control = Arc::new(CalendarControl::default());
    direct_control.set_next(Some(item(NOW_MS + HOUR_MS, "Sans politique")));
    let owner = calendar_connection().id.owner();
    s.registry
        .attach(
            &owner,
            Box::new(CalendarSession::new(Arc::clone(&direct_control))),
        )
        .await
        .unwrap();
    s.start_all().await;
    settle().await;

    assert_eq!(direct_control.reads(), 0);
    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);
    s.shutdown().await;
}

#[tokio::test]
async fn display_setting_does_not_grant_the_calendar() {
    let mut s = Setup::new(Vec::new(), true, true);
    s.calendar
        .set_next(Some(item(NOW_MS + HOUR_MS, "Dentiste")));
    s.start_all().await;
    s.wait_connected().await;
    settle().await;
    assert_eq!(s.calendar.reads(), 0);

    // Turning the display switch on (`hideUpcoming: false`) grants no right.
    s.hidden.store(false, Ordering::SeqCst);
    let mut settings = CoreSettings::default();
    settings.display.hide_upcoming = false;
    s.bus.publish(None, Event::SettingsChanged { settings });
    settle().await;

    assert_eq!(s.calendar.reads(), 0);
    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);
    s.shutdown().await;
}

#[tokio::test]
async fn withdrawn_right_removes_the_shown_event() {
    let mut s = Setup::new(
        vec![whole_rule("list_events", Decision::Allow)],
        true,
        false,
    );
    let event = item(NOW_MS + HOUR_MS, "Dentiste");
    s.calendar.set_next(Some(event.clone()));
    s.start_all().await;
    s.wait_connected().await;
    assert_eq!(s.wait_upcoming().await, Some(event));

    // Withdrawing « Toujours » (back to default « Demander ») removes the event at once.
    s.update_rules(Vec::new()).await;
    assert_eq!(s.wait_upcoming().await, None);
    s.shutdown().await;
}

#[tokio::test]
async fn right_withdrawn_during_a_read_publishes_nothing() {
    let mut s = Setup::new(
        vec![whole_rule("list_events", Decision::Allow)],
        true,
        false,
    );
    s.calendar
        .set_next(Some(item(NOW_MS + HOUR_MS, "Confidentiel")));
    let (started, release) = s.calendar.hold_next();
    s.start_all().await;
    s.wait_connected().await;

    tokio::time::timeout(Duration::from_secs(5), started.notified())
        .await
        .unwrap();
    assert_eq!(s.calendar.reads(), 1);

    // Withdraw the right while the read is in flight, then let it release.
    s.update_rules(vec![whole_rule("list_events", Decision::Ask)])
        .await;
    release.notify_one();
    settle().await;

    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);
    s.shutdown().await;
}

#[tokio::test]
async fn linked_calendar_shows_the_next_event() {
    let mut s = Setup::new(
        vec![whole_rule("list_events", Decision::Allow)],
        true,
        false,
    );
    let calendar_event = item(NOW_MS + HOUR_MS, "Réunion");
    let later_reminder = item(NOW_MS + 2 * HOUR_MS, "Prendre les clés");
    s.calendar.set_next(Some(calendar_event.clone()));
    s.start_all().await;
    s.wait_connected().await;

    assert_eq!(s.wait_upcoming().await, Some(calendar_event));
    // A later reminder does not displace the earlier calendar event.
    s.push_reminder(Some(later_reminder)).await;
    settle().await;
    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);

    // An earlier reminder wins over the calendar event.
    let earlier_reminder = item(NOW_MS + HOUR_MS / 2, "Appeler Alex");
    s.push_reminder(Some(earlier_reminder.clone())).await;
    assert_eq!(s.wait_upcoming().await, Some(earlier_reminder));
    s.shutdown().await;
}

#[tokio::test]
async fn no_linked_calendar_shows_reminders_only() {
    let mut s = Setup::new(
        vec![whole_rule("list_events", Decision::Allow)],
        false,
        false,
    );
    s.start_all().await;
    let reminder = item(NOW_MS + HOUR_MS, "Appeler Alex");
    s.push_reminder(Some(reminder.clone())).await;

    assert_eq!(s.wait_upcoming().await, Some(reminder));
    assert_eq!(s.calendar.reads(), 0);
    s.shutdown().await;
}

#[tokio::test]
async fn disconnected_calendar_removes_its_event() {
    let mut s = Setup::new(
        vec![whole_rule("list_events", Decision::Allow)],
        true,
        false,
    );
    let calendar_event = item(NOW_MS + HOUR_MS, "Dentiste");
    let reminder = item(NOW_MS + 2 * HOUR_MS, "Appeler Alex");
    s.calendar.set_next(Some(calendar_event.clone()));
    s.start_all().await;
    s.wait_connected().await;
    assert_eq!(s.wait_upcoming().await, Some(calendar_event));
    s.push_reminder(Some(reminder.clone())).await;
    settle().await;

    s.connections
        .disconnect(&calendar_connection().id)
        .await
        .unwrap();
    assert_eq!(s.wait_upcoming().await, Some(reminder));
    s.shutdown().await;
}

#[tokio::test]
async fn empty_calendar_shows_reminders_only() {
    let mut s = Setup::new(
        vec![whole_rule("list_events", Decision::Allow)],
        true,
        false,
    );
    s.calendar.set_next(None);
    s.start_all().await;
    s.wait_connected().await;
    settle().await;
    assert_eq!(s.calendar.reads(), 1);
    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);

    let reminder = item(NOW_MS + HOUR_MS, "Appeler Alex");
    s.push_reminder(Some(reminder.clone())).await;
    assert_eq!(s.wait_upcoming().await, Some(reminder));
    s.shutdown().await;
}

#[tokio::test]
async fn hidden_line_reads_no_calendar() {
    let mut s = Setup::new(vec![whole_rule("list_events", Decision::Allow)], true, true);
    s.calendar.set_next(Some(item(NOW_MS + HOUR_MS, "Privé")));
    s.start_all().await;
    s.wait_connected().await;
    settle().await;

    assert_eq!(s.calendar.reads(), 0);
    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);
    s.shutdown().await;
}

#[tokio::test(start_paused = true)]
async fn calendar_rereads_on_unmask_write_event_start_and_five_minutes() {
    let mut s = Setup::new(vec![whole_rule("list_events", Decision::Allow)], true, true);
    let first = item(NOW_MS + 10_000, "Premier");
    s.calendar.set_next(Some(first.clone()));
    s.start_all().await;
    s.wait_connected().await;
    for _ in 0..40 {
        tokio::task::yield_now().await;
    }
    assert_eq!(s.calendar.reads(), 0);

    // 1. Unmask triggers an immediate read.
    s.hidden.store(false, Ordering::SeqCst);
    let mut settings = CoreSettings::default();
    settings.display.hide_upcoming = false;
    s.bus.publish(None, Event::SettingsChanged { settings });
    assert_eq!(s.next_upcoming_paused().await, Some(first));
    assert_eq!(s.calendar.reads(), 1);

    // 2. A write tool on the calendar connection triggers a refresh.
    let updated = item(NOW_MS + 5_000, "Ajouté");
    s.calendar.set_next(Some(updated.clone()));
    let call_id = ToolCallId::new("c-write");
    s.bus.publish(
        None,
        Event::ToolCall {
            call: ToolCall {
                id: call_id.clone(),
                plugin_id: calendar_connection().id.owner(),
                tool: "create_event".to_owned(),
                arguments: json!({}),
                decision: None,
                summary: None,
                label: None,
            },
        },
    );
    s.bus.publish(
        None,
        Event::ToolResult {
            result: ToolResult {
                call_id,
                content: Vec::new(),
                outcome: ToolOutcome::Done,
                undo: None,
                receipt: None,
                awaits: None,
            },
            duration_ms: None,
        },
    );
    assert_eq!(s.next_upcoming_paused().await, Some(updated));
    assert_eq!(s.calendar.reads(), 2);

    // 3. Once the shown event starts, the watcher clears it and re-reads.
    let after_start = item(NOW_MS + HOUR_MS, "Suivant");
    s.calendar.set_next(Some(after_start.clone()));
    s.clock.set(NOW_MS + 5_001);
    tokio::time::advance(Duration::from_millis(5_001)).await;
    // First cleared when started, then replaced by `after_start`.
    let next = match s.next_upcoming_paused().await {
        None => s.next_upcoming_paused().await,
        some => some,
    };
    assert_eq!(next, Some(after_start));
    assert_eq!(s.calendar.reads(), 3);

    // 4. Five minutes later, periodic refresh runs again.
    let refreshed = item(NOW_MS + 30 * 60 * 1_000, "Nouveau");
    s.calendar.set_next(Some(refreshed.clone()));
    s.clock.set(NOW_MS + 5_001 + 5 * 60 * 1_000);
    tokio::time::advance(UPCOMING_REFRESH_EVERY + Duration::from_millis(1)).await;
    assert_eq!(s.next_upcoming_paused().await, Some(refreshed));
    assert_eq!(s.calendar.reads(), 4);

    s.shutdown().await;
}

async fn read_started(started: &tokio::sync::Notify) {
    tokio::time::timeout(Duration::from_secs(5), started.notified())
        .await
        .unwrap();
}

fn publish_hidden(s: &Setup) {
    s.hidden.store(true, Ordering::SeqCst);
    let mut settings = CoreSettings::default();
    settings.display.hide_upcoming = true;
    s.bus.publish(None, Event::SettingsChanged { settings });
}

fn allowed() -> Setup {
    Setup::new(
        vec![whole_rule("list_events", Decision::Allow)],
        true,
        false,
    )
}

#[tokio::test]
async fn hiding_the_line_removes_the_shown_event() {
    let mut s = allowed();
    let event = item(NOW_MS + HOUR_MS, "Privé");
    s.calendar.set_next(Some(event.clone()));
    s.start_all().await;
    s.wait_connected().await;
    assert_eq!(s.wait_upcoming().await, Some(event));

    publish_hidden(&s);
    assert_eq!(s.wait_upcoming().await, None);
    s.shutdown().await;
}

#[tokio::test]
async fn a_read_ending_once_the_line_is_hidden_publishes_nothing() {
    let mut s = allowed();
    s.calendar.set_next(Some(item(NOW_MS + HOUR_MS, "Privé")));
    let (started, release) = s.calendar.hold_next();
    s.start_all().await;
    s.wait_connected().await;
    read_started(&started).await;

    // The setting is hidden but its `settings.changed` is not handled yet.
    s.hidden.store(true, Ordering::SeqCst);
    release.notify_one();
    settle().await;

    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);
    s.shutdown().await;
}

#[tokio::test]
async fn a_calendar_write_once_the_line_is_hidden_reads_nothing() {
    let mut s = allowed();
    let event = item(NOW_MS + HOUR_MS, "Privé");
    s.calendar.set_next(Some(event.clone()));
    s.start_all().await;
    s.wait_connected().await;
    assert_eq!(s.wait_upcoming().await, Some(event));

    // The setting is hidden but its `settings.changed` is not handled yet.
    s.hidden.store(true, Ordering::SeqCst);
    s.publish_calendar_write("c-hidden");
    settle().await;

    assert_eq!(s.calendar.reads(), 1);
    s.shutdown().await;
}

#[tokio::test]
async fn right_is_checked_again_before_publishing() {
    let mut s = allowed();
    s.silence_gate_changes();
    s.calendar
        .set_next(Some(item(NOW_MS + HOUR_MS, "Confidentiel")));
    let (started, release) = s.calendar.hold_next();
    s.start_all().await;
    s.wait_connected().await;
    read_started(&started).await;

    s.update_rules(Vec::new()).await;
    release.notify_one();
    settle().await;

    assert_eq!(s.drain_without_cards(), [] as [Option<UpcomingItem>; 0]);
    s.shutdown().await;
}

#[tokio::test]
async fn an_event_started_during_its_read_is_followed_by_the_next() {
    let mut s = allowed();
    s.calendar.set_next(Some(item(NOW_MS + 1_000, "Commencé")));
    let (started, release) = s.calendar.hold_next();
    s.start_all().await;
    s.wait_connected().await;
    read_started(&started).await;

    let (again, release_again) = s.calendar.hold_next();
    s.clock.set(NOW_MS + 2_000);
    release.notify_one();
    read_started(&again).await;
    let following = item(NOW_MS + HOUR_MS, "Suivant");
    s.calendar.set_next(Some(following.clone()));
    release_again.notify_one();

    assert_eq!(s.wait_upcoming().await, Some(following));
    assert_eq!(s.calendar.reads(), 2);
    s.shutdown().await;
}

#[tokio::test]
async fn a_started_event_leaves_the_line_while_a_read_is_under_way() {
    let mut s = allowed();
    let event = item(NOW_MS + 100, "Imminent");
    s.calendar.set_next(Some(event.clone()));
    s.start_all().await;
    s.wait_connected().await;
    assert_eq!(s.wait_upcoming().await, Some(event));

    let (started, _release) = s.calendar.hold_next();
    s.publish_calendar_write("c-held");
    read_started(&started).await;
    s.clock.set(NOW_MS + 101);

    assert_eq!(s.wait_upcoming().await, None);
    s.shutdown().await;
}

#[tokio::test]
async fn a_read_that_panics_clears_its_event_and_the_source_is_read_again() {
    let mut s = allowed();
    let event = item(NOW_MS + HOUR_MS, "Avant");
    s.calendar.set_next(Some(event.clone()));
    s.start_all().await;
    s.wait_connected().await;
    assert_eq!(s.wait_upcoming().await, Some(event));

    s.calendar.panic_next.store(true, Ordering::SeqCst);
    s.publish_calendar_write("c-panic");
    assert_eq!(s.wait_upcoming().await, None);

    let after = item(NOW_MS + HOUR_MS, "Après");
    s.calendar.set_next(Some(after.clone()));
    s.publish_calendar_write("c-again");
    assert_eq!(s.wait_upcoming().await, Some(after));
    s.shutdown().await;
}

#[tokio::test]
async fn calendar_event_title_is_never_logged() {
    let secret = "MARKER-secret-calendar-event-9a4b";
    let (captured, _guard) = Captured::start();
    let mut s = Setup::new(
        vec![whole_rule("list_events", Decision::Allow)],
        true,
        false,
    );
    s.calendar.set_next(Some(item(NOW_MS + HOUR_MS, secret)));
    s.start_all().await;
    s.wait_connected().await;
    assert_eq!(
        s.wait_upcoming().await,
        Some(item(NOW_MS + HOUR_MS, secret))
    );
    s.update_rules(Vec::new()).await;
    assert_eq!(s.wait_upcoming().await, None);
    s.shutdown().await;

    for line in captured.lines() {
        assert!(
            !line.to_string().contains(secret),
            "event title leaked into log: {line}"
        );
    }
}
