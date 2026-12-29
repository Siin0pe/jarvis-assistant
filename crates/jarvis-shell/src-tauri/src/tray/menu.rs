//! The tray icon's menu: its items, their words, and what each
//! one asks. A leaf: no Tauri, no core, so every action is tested alone.
//!
//! Every item but « Quitter » is a protocol command, never a move made by
//! the shell itself: the views go through `hud.show`, which the core
//! publishes as the `ui.show` the HUD already follows (« Jarvis, plein
//! écran »), and listening through `listen.pause` and `listen.wake`, as the
//! shortcuts do. « Redémarrer et installer » is in the menu only while a
//! downloaded update waits ([`update_waits`]), and sends `update.install`:
//! nothing installs without that click.

use jarvis_protocol::{
    CatalogueError, Catalogues, Command, HudScreen, Lang, ListenState, MessageArgs, UpdateState,
};

/// An item of the menu, in the order shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Item {
    /// Restarts on the downloaded update; shown only while one waits.
    Install,
    /// Shows the main window, in its mode.
    Open,
    /// Reduces Jarvis to the orb.
    Orb,
    /// Pauses listening, or resumes it, by the listening state.
    Listen,
    /// Opens the settings.
    Settings,
    /// Ends Jarvis.
    Quit,
}

impl Item {
    /// Every item, in the menu's order.
    pub(crate) const ALL: [Self; 6] = [
        Self::Install,
        Self::Open,
        Self::Orb,
        Self::Listen,
        Self::Settings,
        Self::Quit,
    ];

    /// Whether the item is in the menu only while a downloaded update waits.
    pub(crate) const fn while_update_waits(self) -> bool {
        matches!(self, Self::Install)
    }

    /// The item's id in the native menu.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Install => "tray.install",
            Self::Open => "tray.open",
            Self::Orb => "tray.orb",
            Self::Listen => "tray.listen",
            Self::Settings => "tray.settings",
            Self::Quit => "tray.quit",
        }
    }

    /// The item of a native menu id; `None` for an id of another menu.
    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.id() == id)
    }
}

/// What an item asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Choice {
    /// A command for the core.
    Send(Command),
    /// End Jarvis: the application exits, `run` stops the core and writes
    /// the last log lines (`run_return`).
    Quit,
}

/// What `item` asks while the menu shows `listen`: the listening item does
/// what its words said when the user chose it.
pub(crate) fn choose(item: Item, listen: ListenState) -> Choice {
    let show = |screen| Choice::Send(Command::HudShow { screen, page: None });
    match item {
        Item::Open => show(HudScreen::Fullscreen),
        Item::Orb => show(HudScreen::Orb),
        Item::Settings => show(HudScreen::Settings),
        Item::Install => Choice::Send(Command::UpdateInstall),
        // At rest a pause changes nothing (`ListenController::pause`): the
        // item starts listening instead, as the wake shortcut does.
        Item::Listen => Choice::Send(match listen {
            ListenState::Active => Command::ListenPause,
            ListenState::Paused | ListenState::Idle => Command::ListenWake,
        }),
        Item::Quit => Choice::Quit,
    }
}

/// The message id of `item`'s words while Jarvis is `listen`.
const fn label_id(item: Item, listen: ListenState) -> &'static str {
    match (item, listen) {
        (Item::Install, _) => "tray-install",
        (Item::Open, _) => "tray-open",
        (Item::Orb, _) => "tray-orb",
        (Item::Settings, _) => "tray-settings",
        (Item::Quit, _) => "tray-quit",
        (Item::Listen, ListenState::Active) => "tray-listen-active",
        (Item::Listen, ListenState::Paused) => "tray-listen-paused",
        (Item::Listen, ListenState::Idle) => "tray-listen-idle",
    }
}

/// The words of `item` while Jarvis is `listen`, in `lang`.
///
/// # Errors
///
/// [`CatalogueError`] when the message is missing or cannot be formatted.
pub(crate) fn label(
    catalogues: &Catalogues,
    lang: Lang,
    item: Item,
    listen: ListenState,
) -> Result<String, CatalogueError> {
    catalogues.format(lang, label_id(item, listen), &MessageArgs::new())
}

/// The words of every item while Jarvis is `listen`, in `lang`.
///
/// # Errors
///
/// [`CatalogueError`] when a message is missing or cannot be formatted.
pub(crate) fn labels(
    catalogues: &Catalogues,
    lang: Lang,
    listen: ListenState,
) -> Result<Vec<(Item, String)>, CatalogueError> {
    Item::ALL
        .into_iter()
        .map(|item| label(catalogues, lang, item, listen).map(|text| (item, text)))
        .collect()
}

/// Whether a downloaded update waits for a restart: the menu then holds
/// « Redémarrer et installer ».
pub(crate) const fn update_waits(update: Option<&UpdateState>) -> bool {
    matches!(update, Some(UpdateState::Ready { .. }))
}

/// The icon's tooltip while Jarvis is `listen`, in `lang`: its name and
/// whether it listens.
///
/// # Errors
///
/// [`CatalogueError`] when the message is missing or cannot be formatted.
pub(crate) fn tooltip(
    catalogues: &Catalogues,
    lang: Lang,
    listen: ListenState,
) -> Result<String, CatalogueError> {
    let id = match listen {
        ListenState::Active => "tray-tooltip-active",
        ListenState::Paused => "tray-tooltip-paused",
        ListenState::Idle => "tray-tooltip-idle",
    };
    catalogues.format(lang, id, &MessageArgs::new())
}

#[cfg(test)]
mod tests {
    use super::{
        Catalogues, Choice, Command, HudScreen, Item, Lang, ListenState, UpdateState, choose,
        label, labels, tooltip, update_waits,
    };

    fn texts() -> Catalogues {
        crate::i18n::catalogues().unwrap()
    }

    #[test]
    fn the_views_are_asked_of_the_core_never_opened_by_the_shell() {
        let send = |item| choose(item, ListenState::Idle);
        assert_eq!(
            send(Item::Open),
            Choice::Send(Command::HudShow {
                screen: HudScreen::Fullscreen,
                page: None
            })
        );
        assert_eq!(
            send(Item::Orb),
            Choice::Send(Command::HudShow {
                screen: HudScreen::Orb,
                page: None
            })
        );
        assert_eq!(
            send(Item::Settings),
            Choice::Send(Command::HudShow {
                screen: HudScreen::Settings,
                page: None
            })
        );
    }

    #[test]
    fn the_listening_item_pauses_a_conversation_and_resumes_a_paused_one() {
        assert_eq!(
            choose(Item::Listen, ListenState::Active),
            Choice::Send(Command::ListenPause)
        );
        assert_eq!(
            choose(Item::Listen, ListenState::Paused),
            Choice::Send(Command::ListenWake)
        );
        assert_eq!(
            choose(Item::Listen, ListenState::Idle),
            Choice::Send(Command::ListenWake)
        );
    }

    #[test]
    fn install_asks_the_core_to_restart_on_the_update() {
        for listen in [ListenState::Idle, ListenState::Active, ListenState::Paused] {
            assert_eq!(
                choose(Item::Install, listen),
                Choice::Send(Command::UpdateInstall)
            );
        }
        assert_eq!(
            label(&texts(), Lang::Fr, Item::Install, ListenState::Idle).unwrap(),
            "Redémarrer et installer"
        );
    }

    #[test]
    fn install_is_in_the_menu_only_while_a_downloaded_update_waits() {
        assert!(Item::Install.while_update_waits());
        for item in Item::ALL.into_iter().filter(|item| *item != Item::Install) {
            assert!(!item.while_update_waits(), "{item:?}");
        }
        let ready = UpdateState::Ready {
            version: "0.2.0".to_owned(),
            notes: String::new(),
            size_bytes: None,
        };
        assert!(update_waits(Some(&ready)));
        assert!(!update_waits(None));
        assert!(!update_waits(Some(&UpdateState::Checking)));
        assert!(!update_waits(Some(&UpdateState::Downloading {
            version: "0.2.0".to_owned(),
            done_bytes: jarvis_protocol::Bytes::new(1),
            total_bytes: Some(jarvis_protocol::Bytes::new(2)),
        })));
        assert!(!update_waits(Some(&UpdateState::Installed {
            version: "0.2.0".to_owned(),
            notes: String::new(),
        })));
    }

    #[test]
    fn quit_ends_jarvis() {
        for listen in [ListenState::Idle, ListenState::Active, ListenState::Paused] {
            assert_eq!(choose(Item::Quit, listen), Choice::Quit);
        }
    }

    #[test]
    fn an_item_is_found_by_its_id_and_only_by_it() {
        for item in Item::ALL {
            assert_eq!(Item::from_id(item.id()), Some(item));
        }
        assert_eq!(Item::from_id("quit"), None);
    }

    #[test]
    fn the_listening_item_says_what_it_will_do() {
        let texts = texts();
        assert_eq!(
            label(&texts, Lang::Fr, Item::Listen, ListenState::Active).unwrap(),
            "Mettre l'écoute en pause"
        );
        assert_eq!(
            label(&texts, Lang::Fr, Item::Listen, ListenState::Paused).unwrap(),
            "Reprendre l'écoute"
        );
        assert_eq!(
            label(&texts, Lang::En, Item::Listen, ListenState::Paused).unwrap(),
            "Resume listening"
        );
        assert_eq!(
            label(&texts, Lang::Fr, Item::Open, ListenState::Idle).unwrap(),
            "Ouvrir Jarvis"
        );
        assert_eq!(
            label(&texts, Lang::En, Item::Open, ListenState::Idle).unwrap(),
            "Open Jarvis"
        );
        assert_eq!(
            label(&texts, Lang::Fr, Item::Quit, ListenState::Idle).unwrap(),
            "Quitter Jarvis"
        );
    }

    #[test]
    fn every_word_of_the_menu_and_tooltip_exists_in_both_languages() {
        let texts = texts();
        for lang in Lang::ALL {
            for listen in [ListenState::Idle, ListenState::Active, ListenState::Paused] {
                let labels = labels(&texts, lang, listen).unwrap();
                assert_eq!(labels.len(), Item::ALL.len(), "{lang:?} {listen:?}");
                assert!(labels.iter().all(|(_, text)| !text.is_empty()));
                let tooltip = tooltip(&texts, lang, listen).unwrap();
                assert!(!tooltip.is_empty(), "{lang:?} {listen:?}");
            }
        }
    }
}
