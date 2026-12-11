use std::sync::Arc;

use jarvis_protocol::{NoticeAction, NoticeLevel, PluginNoticeClear};
use serde_json::json;
use tokio::sync::broadcast::error::TryRecvError;

use super::*;

fn notice(text: &str, tag: Option<&str>) -> PluginNoticeMessage {
    PluginNoticeMessage::Show(PluginNotice {
        level: NoticeLevel::Info,
        text: text.to_owned(),
        spoken: false,
        actions: Vec::new(),
        tag: tag.map(str::to_owned),
    })
}

fn relay(bus: &EventBus) -> NoticeRelay {
    relay_with_voice(bus, true)
}

fn relay_with_voice(bus: &EventBus, voice_output: bool) -> NoticeRelay {
    NoticeRelay::new(
        bus.clone(),
        HashSet::from([PluginId::new("jarvis.mail")]),
        Arc::new(move || voice_output),
    )
}

fn spoken(text: &str) -> PluginNoticeMessage {
    let PluginNoticeMessage::Show(notice) = notice(text, None) else {
        unreachable!("notice builds a notice")
    };
    PluginNoticeMessage::Show(PluginNotice {
        spoken: true,
        ..notice
    })
}

#[test]
fn says_a_notice_aloud_only_when_the_answers_are() {
    for voice_output in [true, false] {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        relay_with_voice(&bus, voice_output).apply(PluginId::new("jarvis.mail"), spoken("x"));
        let Event::Notice { notice } = next(&mut events) else {
            panic!("no notice");
        };
        assert_eq!(notice.spoken, voice_output);
    }
}

fn next(events: &mut tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>) -> Event {
    events.try_recv().unwrap().event
}

#[test]
fn shows_a_notice_of_its_plugin() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    relay(&bus).apply(PluginId::new("jarvis.mail"), notice("Nouveau mail", None));
    let Event::Notice { notice } = next(&mut events) else {
        panic!("no notice");
    };
    assert_eq!(
        notice.plugin_id.as_ref().map(PluginId::as_str),
        Some("jarvis.mail")
    );
    assert_eq!(notice.text, "Nouveau mail");
}

#[test]
fn a_tag_replaces_then_clears_its_notice() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let relay = relay(&bus);
    let mail = PluginId::new("jarvis.mail");
    relay.apply(mail.clone(), notice("1 mail", Some("inbox")));
    let Event::Notice { notice: first } = next(&mut events) else {
        panic!("no notice");
    };
    relay.apply(mail.clone(), notice("2 mails", Some("inbox")));
    assert_eq!(next(&mut events), Event::NoticeClosed { id: first.id });
    let Event::Notice { notice: second } = next(&mut events) else {
        panic!("no second notice");
    };
    relay.apply(
        mail,
        PluginNoticeMessage::Clear(PluginNoticeClear {
            tag: "inbox".to_owned(),
        }),
    );
    assert_eq!(next(&mut events), Event::NoticeClosed { id: second.id });
}

#[test]
fn drops_what_a_plugin_may_not_send() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let relay = relay(&bus);
    // No `notify` right.
    relay.apply(PluginId::new("jarvis.files"), notice("x", None));
    // Too long, too many buttons.
    relay.apply(PluginId::new("jarvis.mail"), notice(&"a".repeat(301), None));
    let button = NoticeAction {
        label: "Ok".to_owned(),
        tool: "mail.read".to_owned(),
        arguments: json!({}),
    };
    let crowded = PluginNoticeMessage::Show(PluginNotice {
        level: NoticeLevel::Info,
        text: "x".to_owned(),
        spoken: false,
        actions: vec![button; 4],
        tag: None,
    });
    relay.apply(PluginId::new("jarvis.mail"), crowded);
    // A clear of an unknown tag changes nothing.
    relay.apply(
        PluginId::new("jarvis.mail"),
        PluginNoticeMessage::Clear(PluginNoticeClear {
            tag: "none".to_owned(),
        }),
    );
    assert_eq!(events.try_recv().unwrap_err(), TryRecvError::Empty);
    // 300 characters fit.
    relay.apply(PluginId::new("jarvis.mail"), notice(&"é".repeat(300), None));
    assert!(matches!(next(&mut events), Event::Notice { .. }));
}

#[test]
fn three_buttons_fit_and_two_untagged_notices_both_show() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let relay = relay(&bus);
    let button = NoticeAction {
        label: "Ok".to_owned(),
        tool: "mail.read".to_owned(),
        arguments: json!({}),
    };
    let furnished = PluginNoticeMessage::Show(PluginNotice {
        level: NoticeLevel::Info,
        text: "x".to_owned(),
        spoken: false,
        actions: vec![button; ACTIONS],
        tag: None,
    });
    relay.apply(PluginId::new("jarvis.mail"), furnished);
    let Event::Notice { notice: first } = next(&mut events) else {
        panic!("no notice");
    };
    relay.apply(PluginId::new("jarvis.mail"), notice("second", None));
    let Event::Notice { notice: second } = next(&mut events) else {
        panic!("no second notice");
    };
    // Untagged: neither replaces the other.
    assert_ne!(first.id, second.id);
    assert_eq!(events.try_recv().unwrap_err(), TryRecvError::Empty);
}

#[tokio::test]
async fn the_relay_ends_when_no_plugin_can_send_any_more() {
    let bus = EventBus::new();
    let (send, received) = mpsc::channel(1);
    let task = tokio::spawn(relay(&bus).run(received));
    drop(send);
    task.await.unwrap();
}
