use tokio::sync::broadcast::error::TryRecvError;

use super::{Delivery, EVENTS_KEPT, Event, EventBus, Lang, NoticeId, NoticeLevel, Theme, TurnId};

#[test]
fn numbers_events_and_gives_each_to_every_subscriber() {
    let bus = EventBus::new();
    let mut hud = bus.subscribe();
    let mut cli = bus.subscribe();
    bus.publish(None, Event::VoiceOutput { enabled: true });
    bus.publish(
        Some(TurnId::new("t1")),
        Event::TurnDelta {
            text: "Bonjour".into(),
        },
    );

    for receiver in [&mut hud, &mut cli] {
        let first = receiver.try_recv().unwrap();
        let second = receiver.try_recv().unwrap();
        assert_eq!((first.seq, second.seq), (1, 2));
        assert!(second.ts_ms >= first.ts_ms);
        assert_eq!(second.turn_id, Some(TurnId::new("t1")));
    }
}

#[test]
fn a_late_subscriber_gets_only_later_events() {
    let bus = EventBus::new();
    bus.publish(None, Event::VoiceOutput { enabled: true });
    let mut late = bus.subscribe();
    bus.publish(None, Event::VoiceOutput { enabled: false });
    assert_eq!(late.try_recv().unwrap().seq, 2);
    assert!(late.try_recv().is_err());
}

#[test]
fn a_subscriber_that_stops_reading_learns_what_it_missed() {
    let bus = EventBus::new();
    let mut stuck = bus.subscribe();
    let mut reader = bus.subscribe();
    let published = EVENTS_KEPT as u64 + 10;
    for seq in 1..=published {
        bus.publish(None, Event::VoiceOutput { enabled: true });
        assert_eq!(reader.try_recv().unwrap().seq, seq);
    }
    // Told how many it missed, never a silent gap, then the oldest kept.
    assert_eq!(stuck.try_recv(), Err(TryRecvError::Lagged(10)));
    assert_eq!(stuck.try_recv().unwrap().seq, 11);
}

#[test]
fn last_seq_names_the_last_event_published() {
    let bus = EventBus::new();
    assert_eq!(bus.last_seq(), 0);
    bus.publish(None, Event::VoiceOutput { enabled: true });
    bus.publish(None, Event::VoiceOutput { enabled: false });
    assert_eq!(bus.last_seq(), 2);
    let mut late = bus.subscribe();
    bus.publish(None, Event::VoiceOutput { enabled: true });
    assert_eq!(late.try_recv().unwrap().seq, bus.last_seq());
}

#[test]
fn publishing_with_no_subscriber_is_fine() {
    let bus = EventBus::new();
    drop(bus.subscribe());
    bus.publish(None, Event::VoiceOutput { enabled: true });
    assert_eq!(bus.subscribe().try_recv(), Err(TryRecvError::Empty));
}

#[test]
fn a_bus_starts_on_the_recorded_theme_and_follows_every_change() {
    let light = Theme {
        plugin_id: None,
        appearance: jarvis_protocol::Appearance::Light,
    };
    let bus = EventBus::with_theme_and_language(light.clone(), Lang::En);
    assert_eq!(bus.theme(), light);
    assert_eq!(EventBus::new().theme(), Theme::default());

    let dark = Theme::default();
    bus.publish(
        None,
        Event::ThemeChanged {
            theme: dark.clone(),
        },
    );
    assert_eq!(bus.theme(), dark);
}

#[test]
fn a_bus_starts_on_the_recorded_language_and_follows_settings_changes() {
    let bus = EventBus::with_theme_and_language(Theme::default(), Lang::En);
    assert_eq!(bus.language(), Lang::En);
    assert_eq!(EventBus::new().language(), Lang::Fr);
    bus.publish(
        None,
        Event::SettingsChanged {
            settings: jarvis_protocol::CoreSettings {
                language: Lang::Fr,
                ..jarvis_protocol::CoreSettings::default()
            },
        },
    );
    assert_eq!(bus.language(), Lang::Fr);
}

#[test]
fn dismissing_an_unknown_or_closed_notice_publishes_nothing() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    bus.dismiss(NoticeId::new("never-shown"));
    assert!(events.try_recv().is_err(), "nothing to close");

    let id = bus.notify_turn(
        None,
        NoticeLevel::Info,
        "rappel".to_owned(),
        Delivery::Shown,
    );
    // Its own `Notice` first, then nothing more moved.
    assert!(matches!(
        events.try_recv().unwrap().event,
        Event::Notice { .. }
    ));
    bus.dismiss(id.clone());
    assert_eq!(
        events.try_recv().unwrap().event,
        Event::NoticeClosed { id: id.clone() }
    );
    // A second click on a notice already closed changes nothing.
    bus.dismiss(id);
    assert!(events.try_recv().is_err(), "no second close");
}

#[test]
fn a_notice_is_spoken_only_when_delivery_says_so() {
    for (delivery, spoken) in [(Delivery::Shown, false), (Delivery::Spoken, true)] {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        bus.notify(NoticeLevel::Warning, "attention".to_owned(), delivery);
        let Event::Notice { notice } = events.try_recv().unwrap().event else {
            panic!("a notice was expected");
        };
        assert_eq!(notice.spoken, spoken, "{delivery:?}");
        assert_eq!(notice.plugin_id, None);
        assert_eq!(notice.text, "attention");
        assert_eq!(notice.level, NoticeLevel::Warning);
    }
}

#[test]
fn a_notice_belongs_to_the_turn_it_was_published_with() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let turn = TurnId::new("t1");
    let id = bus.notify_turn(
        Some(turn.clone()),
        NoticeLevel::Info,
        "x".to_owned(),
        Delivery::Shown,
    );
    let envelope = events.try_recv().unwrap();
    assert_eq!(envelope.turn_id, Some(turn));
    let Event::Notice { notice } = envelope.event else {
        panic!("a notice was expected");
    };
    assert_eq!(notice.id, id);
}

#[test]
fn a_notice_is_spoken_when_the_answers_are() {
    assert_eq!(Delivery::as_answers(true), Delivery::Spoken);
    assert_eq!(Delivery::as_answers(false), Delivery::Shown);
}

#[test]
fn a_notice_evicted_past_the_kept_ones_cannot_be_dismissed() {
    let bus = EventBus::new();
    let mut ids = Vec::new();
    for at in 0..=EVENTS_KEPT {
        ids.push(bus.notify_turn(None, NoticeLevel::Info, at.to_string(), Delivery::Shown));
    }
    // A fresh reader, so the bus's own limit is the only thing at play.
    let mut events = bus.subscribe();
    // The oldest was dropped when the 1,025th came.
    bus.dismiss(ids[0].clone());
    assert!(events.try_recv().is_err(), "nothing to close");
    bus.dismiss(ids[EVENTS_KEPT].clone());
    assert!(matches!(
        events.try_recv().unwrap().event,
        Event::NoticeClosed { .. }
    ));
}
