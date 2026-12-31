use std::sync::Arc;

use jarvis_protocol::{
    CoreSettings, HomeLine, HomeOpen, Lang, Localized, NoticeLevel, PluginHomeLine,
    PluginNoticeAction, PluginNoticeClear, Theme, Timestamp,
};
use serde_json::json;
use tokio::sync::broadcast::error::TryRecvError;

use super::{
    ACTIONS, Event, EventBus, HashSet, NoticeRelay, PluginId, PluginNotice, PluginNoticeMessage,
    mpsc,
};
use crate::home::{HomeBoard, HomeDecl};

/// `en` and `fr`, as a plugin sends a text.
fn both(en: &str, fr: &str) -> Localized {
    Localized::en_fr(en, fr)
}

fn notice(text: &str, tag: Option<&str>) -> PluginNoticeMessage {
    PluginNoticeMessage::Show(PluginNotice {
        level: NoticeLevel::Info,
        text: both(text, text),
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
        HomeBoard::new(bus.clone()),
    )
}

fn button() -> PluginNoticeAction {
    PluginNoticeAction {
        label: both("Read", "Lire"),
        tool: "mail.read".to_owned(),
        arguments: json!({}),
    }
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
fn shows_a_notice_and_its_buttons_in_the_settings_language() {
    for (lang, text, label) in [
        (Lang::En, "New mail", "Read"),
        (Lang::Fr, "Nouveau mail", "Lire"),
    ] {
        let bus = EventBus::with_theme_and_language(Theme::default(), lang);
        let mut events = bus.subscribe();
        let relay = NoticeRelay::new(
            bus.clone(),
            HashSet::from([PluginId::new("jarvis.mail")]),
            Arc::new(|| true),
            HomeBoard::new(bus),
        );
        let mail = PluginNoticeMessage::Show(PluginNotice {
            level: NoticeLevel::Info,
            text: both("New mail", "Nouveau mail"),
            spoken: false,
            actions: vec![button()],
            tag: None,
        });
        relay.apply(PluginId::new("jarvis.mail"), mail);
        let Event::Notice { notice } = next(&mut events) else {
            panic!("no notice");
        };
        assert_eq!(notice.text, text, "{lang:?}");
        assert_eq!(notice.actions[0].label, label, "{lang:?}");
        assert_eq!(notice.actions[0].tool, "mail.read");
    }
}

#[test]
fn a_relayed_notice_follows_a_language_change_on_the_bus() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let relay = relay(&bus);
    bus.publish(
        None,
        Event::SettingsChanged {
            settings: CoreSettings {
                language: Lang::En,
                ..CoreSettings::default()
            },
        },
    );
    assert!(matches!(
        events.try_recv().unwrap().event,
        Event::SettingsChanged { .. }
    ));
    let mail = PluginNoticeMessage::Show(PluginNotice {
        level: NoticeLevel::Info,
        text: both("New mail", "Nouveau mail"),
        spoken: false,
        actions: vec![button()],
        tag: None,
    });
    relay.apply(PluginId::new("jarvis.mail"), mail);
    let Event::Notice { notice } = next(&mut events) else {
        panic!("no notice");
    };
    assert_eq!(notice.text, "New mail");
    assert_eq!(notice.actions[0].label, "Read");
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
    // Too long, in either language, too many buttons.
    relay.apply(PluginId::new("jarvis.mail"), notice(&"a".repeat(301), None));
    let long_in_english = PluginNoticeMessage::Show(PluginNotice {
        level: NoticeLevel::Info,
        text: both(&"a".repeat(301), "x"),
        spoken: false,
        actions: Vec::new(),
        tag: None,
    });
    relay.apply(PluginId::new("jarvis.mail"), long_in_english);
    let crowded = PluginNoticeMessage::Show(PluginNotice {
        level: NoticeLevel::Info,
        text: both("x", "x"),
        spoken: false,
        actions: vec![button(); 4],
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
    let furnished = PluginNoticeMessage::Show(PluginNotice {
        level: NoticeLevel::Info,
        text: both("x", "x"),
        spoken: false,
        actions: vec![button(); ACTIONS],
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

#[test]
fn a_home_line_needs_the_notify_right() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let home = HomeBoard::new(bus.clone());
    let (mail, files) = (PluginId::new("jarvis.mail"), PluginId::new("jarvis.files"));
    let decl = HomeDecl {
        line: true,
        window: true,
        credit: false,
    };
    home.open(&mail, decl);
    home.open(&files, decl);
    let relay = NoticeRelay::new(bus, HashSet::from([mail.clone()]), Arc::new(|| true), home);
    let pushed = |title: &str| {
        PluginNoticeMessage::Home(PluginHomeLine {
            line: Some(HomeLine {
                lead: None,
                text: Localized::new(title),
                until_ms: Some(Timestamp::new(10)),
                open: Some(HomeOpen::Window),
            }),
        })
    };
    relay.apply(files, pushed("from files"));
    relay.apply(mail, pushed("from mail"));
    assert!(matches!(
        next(&mut events),
        Event::HomeChanged { lines } if lines.iter().any(|line| line.text.get(Lang::En) == "from mail")
    ));
}
