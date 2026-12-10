//! `status` and `notice.dismiss` (JAR-138): each field read from the part
//! that owns it, the states only events carry kept by the bus as it
//! publishes them, and a notice closed for every client.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;

use fakes::{Answer, FakeTools, says, text};
use jarvis_core::{Delivery, EventBus, StatusBoard};
use jarvis_protocol::{
    Appearance, Command, CommandOutcome, Event, ListenState, LookMode, LookRect, ModelHealth,
    ModelProfileId, NoticeLevel, PermissionRequest, PlanId, PluginId, PopupId, PopupSurface,
    PrivacyNote, ScreenLookPopup, ShortcutAction, ShortcutState, ShortcutStatus, Theme, ToolPlan,
    UpdateState, VoiceHealth, VoiceMode,
};
use support::{FakeCards, ask, next, setup, until_ended};

#[tokio::test]
async fn status_reads_the_orchestrator_and_the_cards() {
    let mut s = setup(vec![Answer::Hang(text(&["Je"]))], FakeTools::new(&[]), true);
    let cards = Arc::new(FakeCards::default());
    let board = StatusBoard::new(
        EventBus::new(),
        Arc::clone(&s.orchestrator),
        cards.clone(),
        "0.1.0".to_owned(),
    );

    // Before any request: no conversation shown, nothing running.
    let status = board.status();
    assert_eq!(status.version, "0.1.0", "the version of Jarvis that runs");
    assert_eq!(status.listen, ListenState::Idle);
    assert_eq!(status.voice_mode, VoiceMode::Listen);
    assert!(status.voice_output);
    assert_eq!(status.session_id, None);
    assert_eq!(status.active_turn, None);
    assert_eq!(status.profile, ModelProfileId::new("standard"));
    // No state relayed yet: the server's first one.
    assert_eq!(status.model, ModelHealth::Stopped);
    assert_eq!(status.pending_requests, []);

    let turn_id = s.orchestrator.submit(ask("x")).await;
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    let card = PermissionRequest::new(ToolPlan {
        id: PlanId::new("p1"),
        calls: Vec::new(),
        announcement: "Je vais supprimer a.txt.".into(),
        untrusted_sources: Vec::new(),
    });
    cards.pending.lock().push(card.clone());

    let status = board.status();
    assert_eq!(status.active_turn, Some(turn_id.clone()));
    assert_eq!(
        status.session_id,
        Some(s.orchestrator.session().id),
        "the conversation of the running turn"
    );
    assert_eq!(status.pending_requests, [card]);

    s.orchestrator.interrupt(&turn_id).await.unwrap();
    until_ended(&mut s.events, &turn_id).await;
    assert_eq!(board.status().active_turn, None);
}

#[tokio::test]
async fn status_answers_the_status_command_only() {
    let s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    let board = StatusBoard::new(
        EventBus::new(),
        Arc::clone(&s.orchestrator),
        Arc::new(FakeCards::default()),
        "0.1.0".to_owned(),
    );
    let outcome = board.try_handle(Command::Status).unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Status {
            core: Box::new(board.status())
        }
    );
    assert_eq!(
        board.try_handle(Command::ProfileList),
        Err(Command::ProfileList)
    );
}

#[tokio::test]
async fn status_reads_the_states_the_bus_carried() {
    let s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    let bus = EventBus::new();
    let board = StatusBoard::new(
        bus.clone(),
        Arc::clone(&s.orchestrator),
        Arc::new(FakeCards::default()),
        "0.1.0".to_owned(),
    );

    // Before any event: nothing reported yet, no update check pretended.
    let status = board.status();
    assert_eq!(status.voice, None);
    assert_eq!(status.theme, Theme::default());
    assert_eq!(status.update, None);
    assert_eq!(status.notices, []);
    assert!(!status.speaking);

    bus.publish(None, Event::SpeechState { speaking: true });
    bus.publish(
        None,
        Event::ModelHealth {
            health: ModelHealth::Ready,
        },
    );
    bus.publish(
        None,
        Event::VoiceHealth {
            health: VoiceHealth::NoDevice,
        },
    );
    bus.publish(
        None,
        Event::ThemeChanged {
            theme: mail_theme(),
        },
    );
    bus.publish(
        None,
        Event::UpdateState {
            state: UpdateState::Checking,
        },
    );
    bus.notify(NoticeLevel::Warning, "un".into(), Delivery::Shown);
    let closed = bus.notify_turn(None, NoticeLevel::Info, "deux".into(), Delivery::Shown);
    bus.publish(None, Event::NoticeClosed { id: closed });

    // Read at once: the bus keeps them as it publishes, no reader to lag.
    let status = board.status();
    assert_eq!(status.voice, Some(VoiceHealth::NoDevice));
    assert_eq!(status.theme, mail_theme());
    assert_eq!(status.update, Some(UpdateState::Checking));
    let texts: Vec<_> = status.notices.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, ["un"]);
    assert!(
        status.speaking,
        "the voice plays until `speech.state` says it stopped"
    );
}

#[tokio::test]
async fn status_carries_the_settings_and_the_shortcuts_for_a_fresh_client() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    let bus = EventBus::new();
    let board = StatusBoard::new(
        bus.clone(),
        Arc::clone(&s.orchestrator),
        Arc::new(FakeCards::default()),
        "0.1.0".to_owned(),
    );

    // The settings in use, recorded or changed since the start: the HUD reads
    // them instead of its own defaults (JAR-233).
    assert_eq!(board.status().settings, s.orchestrator.settings());

    // The shell publishes the shortcuts during its setup, before the page
    // opens its feed: the bus keeps them for the first snapshot.
    assert_eq!(board.status().shortcuts, []);
    let shortcuts = vec![
        ShortcutStatus {
            action: ShortcutAction::Wake,
            keys: "Control+Space".to_owned(),
            state: ShortcutState::Active,
        },
        ShortcutStatus {
            action: ShortcutAction::Stop,
            keys: "Control+Shift+KeyS".to_owned(),
            state: ShortcutState::Refused,
        },
    ];
    bus.publish(
        None,
        Event::ShortcutsState {
            shortcuts: shortcuts.clone(),
        },
    );
    assert_eq!(board.status().shortcuts, shortcuts);
}

#[tokio::test]
async fn status_reads_the_theme_recorded_before_any_event_and_a_voice_that_is_off() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    let board = StatusBoard::new(
        EventBus::with_theme(mail_theme()),
        Arc::clone(&s.orchestrator),
        Arc::new(FakeCards::default()),
        "0.1.0".to_owned(),
    );

    let status = board.status();
    assert!(!status.voice_output, "the setting says the voice is off");
    assert_eq!(
        status.theme,
        mail_theme(),
        "the theme recorded for a restart"
    );
    // The model's health belongs to the orchestrator, never to a state the
    // bus carries.
    assert_eq!(status.model, ModelHealth::Stopped);
}

#[tokio::test]
async fn notice_dismiss_closes_the_notice_for_every_client() {
    let s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    let bus = EventBus::new();
    let board = StatusBoard::new(
        bus.clone(),
        Arc::clone(&s.orchestrator),
        Arc::new(FakeCards::default()),
        "0.1.0".to_owned(),
    );
    let id = bus.notify_turn(None, NoticeLevel::Warning, "un".into(), Delivery::Shown);
    let mut events = bus.subscribe();

    let dismiss = Command::NoticeDismiss { id: id.clone() };
    assert_eq!(
        board.try_handle(dismiss.clone()),
        Ok(CommandOutcome::Accepted)
    );
    assert_eq!(board.status().notices, []);
    assert_eq!(events.try_recv().unwrap().event, Event::NoticeClosed { id });
    // Closed already, or by another client: accepted, nothing published.
    assert_eq!(board.try_handle(dismiss), Ok(CommandOutcome::Accepted));
    assert!(events.try_recv().is_err());
}

#[tokio::test]
async fn popup_close_closes_the_popup_for_every_client() {
    let s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    let bus = EventBus::new();
    let board = StatusBoard::new(
        bus.clone(),
        Arc::clone(&s.orchestrator),
        Arc::new(FakeCards::default()),
        "0.1.0".to_owned(),
    );
    let mut events = bus.subscribe();
    let id = PopupId::new("p1");
    bus.publish(
        None,
        Event::PopupShown {
            popup_id: id.clone(),
            plugin_id: PluginId::new("jarvis.screen"),
            surface: PopupSurface::ScreenLook(ScreenLookPopup {
                mode: LookMode::Screen,
                area: LookRect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                exchange: None,
            }),
            privacy: PrivacyNote::NothingSent,
        },
    );
    assert!(matches!(
        events.try_recv().unwrap().event,
        Event::PopupShown { .. }
    ));

    let close = Command::PopupClose {
        popup_id: id.clone(),
    };
    assert_eq!(
        board.try_handle(close.clone()),
        Ok(CommandOutcome::Accepted)
    );
    assert_eq!(
        events.try_recv().unwrap().event,
        Event::PopupClosed { popup_id: id }
    );
    // Closed already, or by another client: accepted, nothing published.
    assert_eq!(board.try_handle(close), Ok(CommandOutcome::Accepted));
    assert!(events.try_recv().is_err());
}

/// The mail plugin's colors, light.
fn mail_theme() -> Theme {
    Theme {
        plugin_id: Some(PluginId::new("jarvis.mail")),
        appearance: Appearance::Light,
    }
}
