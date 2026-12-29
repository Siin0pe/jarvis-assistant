use std::sync::atomic::{AtomicUsize, Ordering};

use jarvis_protocol::CoreSettings;
use tauri::{PhysicalPosition, PhysicalSize};

use super::{
    Applied, Arc, Area, Cause, Changes, Command, CommandError, CommandOutcome, DisplayMode,
    DisplaySettings, Event, EventEnvelope, Handler, LogicalSize, MainNow, Plan, Screen, ScreenInfo,
    ScreenService, Step, broadcast, follow, prepare, sizes,
};

fn windowed() -> DisplaySettings {
    DisplaySettings {
        mode: DisplayMode::Windowed,
        ..DisplaySettings::default()
    }
}

/// A Full HD screen that starts at `x`.
fn screen_at(x: i32) -> Screen {
    let area = Area {
        position: PhysicalPosition::new(x, 0),
        size: PhysicalSize::new(1920, 1080),
    };
    Screen {
        id: format!("at {x}"),
        primary: x == 0,
        area,
        work: area,
        scale: 1.0,
    }
}

fn plan(settings: &DisplaySettings, screen: &Screen) -> Plan {
    Plan::of(settings, screen, LogicalSize::new(1280.0, 800.0))
}

/// Windows as `settings` ask on `screen`, as a start leaves them.
fn applied(settings: &DisplaySettings, screen: &Screen) -> Applied {
    Applied {
        main: Some(plan(settings, screen)),
        orb: Some(screen.clone()),
        orb_size: None,
    }
}

#[test]
fn a_move_reported_as_a_resize_does_not_place_the_orb_again() {
    let mut applied = Applied::default();
    let small = PhysicalSize::new(96, 96);
    assert!(applied.orb_resizes(small));
    assert!(!applied.orb_resizes(small));
    assert!(applied.orb_resizes(PhysicalSize::new(356, 200)));
    assert!(applied.orb_resizes(small));
}

#[test]
fn a_hidden_main_window_changes_only_when_it_comes_back() {
    let screen = screen_at(0);
    let mut applied = applied(&DisplaySettings::default(), &screen);
    let away = applied.next(&screen, plan(&windowed(), &screen), MainNow::Away);
    assert_eq!(
        away,
        Changes {
            orb: false,
            main: Vec::new()
        }
    );
    let back = applied.next(&screen, plan(&windowed(), &screen), MainNow::Shown);
    assert!(back.main.contains(&Step::Frame(true)));
    // An event its own change sends back finds nothing more to do.
    let again = applied.next(&screen, plan(&windowed(), &screen), MainNow::Shown);
    assert_eq!(again.main, []);
}

#[test]
fn the_orb_follows_the_screen_while_the_main_window_is_hidden() {
    let (left, right) = (screen_at(0), screen_at(1920));
    let settings = DisplaySettings::default();
    let mut applied = applied(&settings, &left);
    assert!(
        applied
            .next(&right, plan(&settings, &right), MainNow::Away)
            .orb
    );
    assert!(
        !applied
            .next(&right, plan(&settings, &right), MainNow::Away)
            .orb
    );
    // The main window goes there too, once back.
    let back = applied.next(&right, plan(&settings, &right), MainNow::Shown);
    assert!(
        back.main
            .contains(&Step::FillAt(PhysicalPosition::new(1920, 0)))
    );
}

#[test]
fn a_window_left_on_a_screen_that_is_gone_is_placed_again() {
    let screen = screen_at(0);
    let mut applied = applied(&windowed(), &screen);
    let shown = applied.next(&screen, plan(&windowed(), &screen), MainNow::Shown);
    assert_eq!(shown.main, []);
    let lost = applied.next(&screen, plan(&windowed(), &screen), MainNow::Lost);
    assert_eq!(lost.main, plan(&windowed(), &screen).steps(None));
}

fn covering() -> [DisplaySettings; 2] {
    [DisplayMode::Fullscreen, DisplayMode::Borderless].map(|mode| DisplaySettings {
        mode,
        ..DisplaySettings::default()
    })
}

#[test]
fn a_main_window_whose_screen_is_unplugged_covers_the_one_that_stands_in_once() {
    for settings in covering() {
        let (gone, stands_in) = (screen_at(1920), screen_at(0));
        let mut applied = applied(&settings, &gone);
        for (now, steps) in [
            (
                MainNow::Lost,
                plan(&settings, &stands_in).steps(Some(&plan(&settings, &gone))),
            ),
            // Its own steps move it, wherever the system puts it.
            (MainNow::Shown, Vec::new()),
            (MainNow::Lost, Vec::new()),
        ] {
            let seen = applied.seen_after(Cause::MainMoved, now);
            let changes = applied.next(&stands_in, plan(&settings, &stands_in), seen);
            assert_eq!(changes.main, steps);
        }
    }
}

#[test]
fn a_failed_change_waits_for_more_than_a_move_of_the_main_window() {
    let [settings, _] = covering();
    let mut applied = applied(&settings, &screen_at(0));
    applied.main = None;
    for now in [MainNow::Shown, MainNow::Lost] {
        assert_eq!(applied.seen_after(Cause::MainMoved, now), MainNow::Away);
        assert_eq!(applied.seen_after(Cause::Asked, now), now);
    }
}

#[test]
fn a_failed_change_is_run_whole_at_the_next_occasion() {
    let screen = screen_at(0);
    let mut applied = applied(&windowed(), &screen);
    applied.main = None;
    let retried = applied.next(&screen, plan(&windowed(), &screen), MainNow::Shown);
    assert_eq!(retried.main, plan(&windowed(), &screen).steps(None));
}

fn changed(seq: u64, settings: CoreSettings) -> EventEnvelope {
    EventEnvelope {
        seq,
        ts_ms: jarvis_protocol::Millis::new(0),
        turn_id: None,
        event: Event::SettingsChanged { settings },
    }
}

/// How many times the windows are settled for `events`, in a bus that holds
/// `room` of them.
async fn settled(room: usize, events: Vec<EventEnvelope>) -> usize {
    let (bus, receiver) = broadcast::channel(room);
    for event in events {
        bus.send(event).unwrap();
    }
    drop(bus);
    let calls = AtomicUsize::new(0);
    follow(receiver, DisplaySettings::default(), || {
        calls.fetch_add(1, Ordering::Relaxed);
    })
    .await;
    calls.into_inner()
}

#[tokio::test]
async fn only_a_change_of_the_display_settles_the_windows() {
    let base = CoreSettings::default();
    let other = CoreSettings {
        memory: false,
        ..base.clone()
    };
    let display = CoreSettings {
        display: windowed(),
        ..base
    };
    let events = vec![
        changed(1, other),
        changed(2, display.clone()),
        changed(3, display),
    ];
    assert_eq!(settled(8, events).await, 1);
}

#[tokio::test]
async fn a_lag_settles_the_windows() {
    let same = CoreSettings::default();
    let other = changed(
        2,
        CoreSettings {
            memory: false,
            ..same.clone()
        },
    );
    // Once for the lag, once for the first settings seen after it.
    assert_eq!(settled(1, vec![changed(1, same), other]).await, 2);
}

#[tokio::test]
async fn a_change_back_to_what_was_seen_before_a_lag_settles_the_windows() {
    // The change to a window is lost, and settled by the lag alone.
    let first = CoreSettings::default();
    let lost = CoreSettings {
        display: windowed(),
        ..first.clone()
    };
    let events = vec![changed(1, lost), changed(2, first)];
    assert_eq!(settled(1, events).await, 2);
}

#[test]
fn only_the_whole_primary_screen_is_left_to_the_configuration() {
    let config: tauri::Config =
        serde_json::from_str(include_str!("../../../tauri.conf.json")).unwrap();
    let filled_after = |settings: &DisplaySettings| {
        let mut main = config.app.windows[0].clone();
        assert!(main.fullscreen);
        prepare(settings, &mut main);
        main.fullscreen
    };
    assert!(filled_after(&DisplaySettings::default()));
    assert!(!filled_after(&windowed()));
    assert!(!filled_after(&DisplaySettings {
        resolution: jarvis_protocol::PixelSize::new(1280, 720),
        ..DisplaySettings::default()
    }));
    assert!(!filled_after(&DisplaySettings {
        screen: Some("other".to_owned()),
        ..DisplaySettings::default()
    }));
}

/// A service whose system answers `screens`, or nothing.
fn service(screens: Option<Vec<ScreenInfo>>) -> Arc<ScreenService> {
    Arc::new(ScreenService {
        read: Box::new(move |answer| {
            if let Some(screens) = screens.clone() {
                answer.send(screens).unwrap();
            }
        }),
    })
}

#[tokio::test]
async fn the_screens_are_answered_and_other_commands_given_back() {
    let one = sizes::describe(&screen_at(0), true).unwrap();
    let service = service(Some(vec![one]));
    let Ok(CommandOutcome::Screens { screens, .. }) =
        service.try_handle(Command::DisplayScreens).await
    else {
        panic!("no screens");
    };
    assert_eq!(screens.len(), 1);
    assert_eq!(
        service.try_handle(Command::Status).await,
        Err(Command::Status)
    );
}

#[tokio::test]
async fn screens_that_cannot_be_read_are_a_refusal() {
    for unread in [None, Some(Vec::new())] {
        assert!(matches!(
            service(unread).try_handle(Command::DisplayScreens).await,
            Ok(CommandOutcome::Rejected {
                error: CommandError::Unavailable { .. }
            })
        ));
    }
}
