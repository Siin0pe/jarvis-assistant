//! The notice a reminder rings, its tag, and the notification that carries
//! it to the core.

use jarvis_protocol::{
    PLUGIN_NOTICE_CLEAR_METHOD, PLUGIN_NOTICE_METHOD, PluginNoticeClear, PluginNoticeMessage,
};
use serde_json::json;

use super::*;

fn due(text: &str) -> Due {
    Due {
        id: "rem-1".into(),
        text: text.into(),
        occurrence_ms: 0,
    }
}

#[test]
fn a_reminder_rings_with_its_two_buttons_and_its_tag() {
    let notice = notice(&due("appeler Paul"));
    assert_eq!(notice.text, "Rappel : appeler Paul.");
    assert_eq!(notice.level, NoticeLevel::Info);
    assert!(notice.spoken);
    assert_eq!(notice.tag.as_deref(), Some("reminder-rem-1"));
    assert_eq!(notice.actions.len(), 2);
    assert_eq!(notice.actions[0].label, "C'est fait");
    assert_eq!(notice.actions[0].tool, "reminders.done");
    assert_eq!(notice.actions[0].arguments, json!({ "id": "rem-1" }));
    assert_eq!(notice.actions[1].label, "Plus tard");
    assert_eq!(notice.actions[1].tool, "reminders.snooze");
    assert_eq!(
        notice.actions[1].arguments,
        json!({ "id": "rem-1", "minutes": 10 })
    );
}

#[test]
fn a_text_that_ends_with_a_period_keeps_one() {
    assert_eq!(notice(&due("appeler Paul.")).text, "Rappel : appeler Paul.");
}

#[test]
fn the_notifications_use_the_protocol_methods() {
    let shown =
        notification(&PluginNoticeMessage::Show(notice(&due("x")))).expect("a notification");
    assert_eq!(shown.method, PLUGIN_NOTICE_METHOD);
    let clear = notification(&PluginNoticeMessage::Clear(PluginNoticeClear {
        tag: "reminder-rem-1".into(),
    }))
    .expect("a notification");
    assert_eq!(clear.method, PLUGIN_NOTICE_CLEAR_METHOD);
    assert_eq!(clear.params, Some(json!({ "tag": "reminder-rem-1" })));
}

#[test]
fn a_tag_is_the_reminders_own() {
    assert_eq!(tag("rem-7"), "reminder-rem-7");
}
