//! Wire contract of the screens the core opens (`hud.show`, `ui.show`):
//! a page belongs to the settings screen only.

use jarvis_protocol::{HudScreen, HudView};

#[test]
fn a_screen_opens_the_view_it_names() {
    assert_eq!(HudScreen::Orb.view(None), Some(HudView::Orb));
    assert_eq!(HudScreen::Fullscreen.view(None), Some(HudView::Fullscreen));
    assert_eq!(HudScreen::History.view(None), Some(HudView::History));
    assert_eq!(HudScreen::Back.view(None), Some(HudView::Back));
    assert_eq!(
        HudScreen::Settings.view(None),
        Some(HudView::Settings { page: None })
    );
    assert_eq!(
        HudScreen::Settings.view(Some("listening".into())),
        Some(HudView::Settings {
            page: Some("listening".into())
        })
    );
    for screen in [
        HudScreen::Orb,
        HudScreen::Fullscreen,
        HudScreen::History,
        HudScreen::Back,
    ] {
        assert_eq!(screen.view(Some("model".into())), None, "{screen:?}");
    }
}
