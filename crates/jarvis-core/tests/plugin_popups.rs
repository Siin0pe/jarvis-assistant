//! A plugin shows a popup (JAR-169): only a surface it declares, only while
//! it runs, and the user's `popup.close` ends it for every client.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/mcp.rs"]
mod mcp;
#[path = "support/plugin_host.rs"]
mod plugin_host;

use jarvis_protocol::{
    Event, FrontSurface, LookMode, LookRect, PluginId, PluginState, PopupDecl, PopupError,
    PopupSurface, PopupSurfaceKind, PrivacyNote, ScreenLookPopup,
};
use mcp::{FakeLauncher, FakePluginStore};
use plugin_host::{Setup, next, plugin, state_of};

fn look() -> PopupSurface {
    PopupSurface::ScreenLook(ScreenLookPopup {
        mode: LookMode::Zone,
        area: LookRect {
            x: 1,
            y: 2,
            width: 30,
            height: 40,
        },
        exchange: None,
    })
}

/// The screen plugin, declaring one `screen_look` popup, `enabled` or not.
fn screen(enabled: bool) -> Setup {
    let mut screen = plugin("jarvis.screen", "screen", enabled, Vec::new());
    screen.manifest.front = Some(FrontSurface {
        widgets: Vec::new(),
        popups: vec![PopupDecl {
            id: "look".into(),
            surface: PopupSurfaceKind::ScreenLook,
        }],
    });
    plugin_host::setup(
        FakeLauncher::with(&[("screen", &["screen.look"])]),
        vec![screen],
        FakePluginStore::default(),
    )
}

async fn running(setup: &mut Setup) {
    setup.host.start();
    while state_of(&mut setup.events, "jarvis.screen").await != PluginState::Running {}
}

fn id() -> PluginId {
    PluginId::new("jarvis.screen")
}

#[tokio::test]
async fn a_running_plugin_shows_the_popup_it_declares() {
    let mut s = screen(true);
    running(&mut s).await;
    let popup_id = s
        .host
        .show_popup(&id(), "look", look(), PrivacyNote::AnalyzedLocallyNotSaved)
        .unwrap();
    let shown = next(&mut s.events, |event| match event {
        Event::PopupShown {
            popup_id,
            plugin_id,
            privacy,
            ..
        } => Some((popup_id, plugin_id, privacy)),
        _ => None,
    })
    .await;
    assert_eq!(
        shown,
        (popup_id.clone(), id(), PrivacyNote::AnalyzedLocallyNotSaved)
    );

    s.bus.close_popup(popup_id.clone());
    let closed = next(&mut s.events, |event| match event {
        Event::PopupClosed { popup_id } => Some(popup_id),
        _ => None,
    })
    .await;
    assert_eq!(closed, popup_id);
}

#[tokio::test]
async fn a_plugin_shows_nothing_it_does_not_declare() {
    let mut s = screen(true);
    running(&mut s).await;
    let privacy = PrivacyNote::NothingSent;
    assert_eq!(
        s.host.show_popup(&id(), "other", look(), privacy),
        Err(PopupError::NotDeclared {
            plugin: "jarvis.screen".into(),
            popup: "other".into()
        })
    );
    let sources = PopupSurface::Sources(jarvis_protocol::SourcesPopup {
        question: String::new(),
        query: String::new(),
        answer: Vec::new(),
        sources: Vec::new(),
    });
    assert_eq!(
        s.host.show_popup(&id(), "look", sources, privacy),
        Err(PopupError::WrongSurface {
            popup: "look".into(),
            declared: PopupSurfaceKind::ScreenLook,
            given: PopupSurfaceKind::Sources,
        })
    );
    assert_eq!(
        s.host
            .show_popup(&PluginId::new("jarvis.ghost"), "look", look(), privacy),
        Err(PopupError::UnknownPlugin("jarvis.ghost".into()))
    );
}

#[tokio::test]
async fn a_plugin_that_does_not_run_shows_nothing() {
    let s = screen(false);
    assert_eq!(
        s.host
            .show_popup(&id(), "look", look(), PrivacyNote::NothingSent),
        Err(PopupError::NotRunning("jarvis.screen".into()))
    );
}

#[tokio::test]
async fn data_that_breaks_a_rule_is_not_published() {
    let mut s = screen(true);
    running(&mut s).await;
    let PopupSurface::ScreenLook(mut broken) = look() else {
        unreachable!()
    };
    broken.area.width = 0;
    let result = s.host.show_popup(
        &id(),
        "look",
        PopupSurface::ScreenLook(broken),
        PrivacyNote::NothingSent,
    );
    assert!(matches!(result, Err(PopupError::Invalid(_))));
    while let Ok(envelope) = s.events.try_recv() {
        assert!(!matches!(envelope.event, Event::PopupShown { .. }));
    }
}
