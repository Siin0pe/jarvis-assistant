//! Jarvis's icon in the notification area, built with Tauri's
//! tray (`tray-icon` feature): a left click opens the main window, the
//! right click's menu opens it, reduces Jarvis to the orb, pauses or
//! resumes listening, opens the settings, or quits; while a downloaded
//! update waits, its first item restarts on it.
//!
//! The shell decides nothing here: an item is a protocol command for the
//! core ([`menu::choose`]), queued in order in a bounded queue like the
//! shortcuts' presses (the menu runs on the main thread, which must not
//! wait), and « Quitter »
//! ends the application, so that `run` stops the core and writes the last
//! log lines after `run_return`. The menu is built from Rust: no window's
//! capability grants anything for it.
//!
//! Per system (ADR-0048): on Linux the icon is an AppIndicator, which reports no click and shows
//! no tooltip, so « Ouvrir Jarvis » in its menu is the way back; on Windows
//! the user, not Jarvis, decides whether the icon stays in view.

mod follow;
mod menu;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use jarvis_protocol::{Catalogues, Lang, ListenState};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::Jarvis;
use crate::shortcuts::{CommandSink, to_core};
use follow::{Actions, Seen, Shown, follow};
use menu::{Item, update_waits};

/// The tray icon's id.
const TRAY_ID: &str = "jarvis";

/// The tray icon, kept in Tauri's state: dropping it stops following the
/// listening state.
pub(crate) struct Tray<R: Runtime> {
    _icon: TrayIcon<R>,
    _follow: DropGuard,
}

/// The listening item and the icon, whose words follow the listening
/// state and the language, and « Redémarrer et installer », in the menu
/// while an update waits.
struct NativeShown<R: Runtime> {
    app: AppHandle<R>,
    listen: MenuItem<R>,
    icon: TrayIcon<R>,
    menu: Menu<R>,
    install: MenuItem<R>,
    /// Every item of the menu, for the words of a language change.
    items: Vec<(Item, MenuItem<R>)>,
    /// Whether `install` is in `menu`; changed on the main thread only.
    install_shown: Arc<AtomicBool>,
}

/// Puts `install` first in `menu` while `waits`, takes it out otherwise.
/// On the main thread, where the native menu lives.
fn place_install<R: Runtime>(
    menu: &Menu<R>,
    install: &MenuItem<R>,
    shown: &AtomicBool,
    waits: bool,
) {
    if shown.load(Ordering::Relaxed) == waits {
        return;
    }
    let placed = if waits {
        menu.insert(install, 0)
    } else {
        menu.remove(install)
    };
    match placed {
        Ok(()) => shown.store(waits, Ordering::Relaxed),
        Err(err) => tracing::warn!(error = %err, "the tray menu's install item could not change"),
    }
}

impl<R: Runtime> Shown for NativeShown<R> {
    /// Changes the words on the main thread, where the native menu lives:
    /// called from elsewhere, Tauri's setters would wait for it. The main
    /// thread runs its tasks in the order they were sent.
    fn show(&self, actions: &Arc<Actions>, listen: ListenState) {
        let item = self.listen.clone();
        let icon = self.icon.clone();
        let actions = Arc::clone(actions);
        // A click runs on the main thread too: it sees both or neither.
        let changed = self.app.run_on_main_thread(move || {
            actions.settle(listen);
            let lang = actions.lang();
            let label = match menu::label(actions.catalogues(), lang, Item::Listen, listen) {
                Ok(text) => text,
                Err(err) => {
                    tracing::error!(error = %err, "the tray menu's listening item cannot be written");
                    return;
                }
            };
            let tooltip = match menu::tooltip(actions.catalogues(), lang, listen) {
                Ok(text) => text,
                Err(err) => {
                    tracing::error!(error = %err, "the tray icon's tooltip cannot be written");
                    return;
                }
            };
            if let Err(err) = item.set_text(label) {
                tracing::warn!(error = %err, "the tray menu's listening item could not change");
            }
            if let Err(err) = icon.set_tooltip(Some(tooltip)) {
                tracing::debug!(error = %err, "the tray icon's tooltip could not change");
            }
        });
        if let Err(err) = changed {
            tracing::debug!(error = %err, "the tray menu cannot follow: the application ends");
        }
    }

    fn show_update(&self, waits: bool) {
        let menu = self.menu.clone();
        let install = self.install.clone();
        let shown = Arc::clone(&self.install_shown);
        let changed = self
            .app
            .run_on_main_thread(move || place_install(&menu, &install, &shown, waits));
        if let Err(err) = changed {
            tracing::debug!(error = %err, "the tray menu cannot follow: the application ends");
        }
    }

    fn show_language(&self, actions: &Arc<Actions>, lang: Lang) {
        let items = self.items.clone();
        let icon = self.icon.clone();
        let actions = Arc::clone(actions);
        let changed = self.app.run_on_main_thread(move || {
            actions.set_lang(lang);
            let listen = actions.listen();
            let labels = match menu::labels(actions.catalogues(), lang, listen) {
                Ok(labels) => labels,
                Err(err) => {
                    tracing::error!(error = %err, "the tray menu's words cannot be written");
                    return;
                }
            };
            let tooltip = match menu::tooltip(actions.catalogues(), lang, listen) {
                Ok(text) => text,
                Err(err) => {
                    tracing::error!(error = %err, "the tray icon's tooltip cannot be written");
                    return;
                }
            };
            for (item, handle) in items {
                let Some((_, text)) = labels.iter().find(|(each, _)| *each == item) else {
                    continue;
                };
                if let Err(err) = handle.set_text(text.as_str()) {
                    tracing::warn!(error = %err, ?item, "a tray menu item's words could not change");
                }
            }
            if let Err(err) = icon.set_tooltip(Some(tooltip)) {
                tracing::debug!(error = %err, "the tray icon's tooltip could not change");
            }
        });
        if let Err(err) = changed {
            tracing::debug!(error = %err, "the tray menu cannot follow: the application ends");
        }
    }
}

/// The native menu, built in `lang` while Jarvis is `listen`, with
/// « Redémarrer et installer » first when an update `waits`.
struct Built<R: Runtime> {
    menu: Menu<R>,
    listen: MenuItem<R>,
    install: MenuItem<R>,
    items: Vec<(Item, MenuItem<R>)>,
    install_shown: Arc<AtomicBool>,
}

/// Builds the tray's menu.
fn build_menu<R: Runtime>(
    app: &AppHandle<R>,
    catalogues: &Catalogues,
    lang: Lang,
    listen: ListenState,
    waits: bool,
) -> anyhow::Result<Built<R>> {
    let item = |item: Item| -> anyhow::Result<MenuItem<R>> {
        let text = menu::label(catalogues, lang, item, listen)?;
        let built = MenuItem::with_id(app, item.id(), text, true, None::<&str>)?;
        Ok(built)
    };
    let tray_menu = Menu::new(app)?;
    let install_item = item(Item::Install)?;
    let install_shown = Arc::new(AtomicBool::new(false));
    place_install(&tray_menu, &install_item, &install_shown, waits);
    let mut items = vec![(Item::Install, install_item.clone())];
    let mut listen_item = None;
    for each in Item::ALL {
        if each.while_update_waits() {
            continue;
        }
        if each == Item::Quit {
            tray_menu.append(&PredefinedMenuItem::separator(app)?)?;
        }
        let built = item(each)?;
        tray_menu.append(&built)?;
        if each == Item::Listen {
            listen_item = Some(built.clone());
        }
        items.push((each, built));
    }
    let listen_item = listen_item.ok_or_else(|| anyhow::anyhow!("no listening item"))?;
    Ok(Built {
        menu: tray_menu,
        listen: listen_item,
        install: install_item,
        items,
        install_shown,
    })
}

/// Puts Jarvis's icon in the notification area, in `lang`, its commands
/// going to `jarvis`'s orchestrator. Call it in `setup`, on the main
/// thread.
///
/// # Errors
///
/// When the system has no notification area Tauri can use, or the menu
/// cannot be built.
pub(crate) fn install<R: Runtime>(
    app: &AppHandle<R>,
    jarvis: &Arc<Jarvis>,
    lang: Lang,
) -> anyhow::Result<()> {
    // Subscribed before the first state is read: no change falls between.
    let events = jarvis.bus().subscribe();
    let listen = jarvis.orchestrator().listen_state();
    let waits = update_waits(jarvis.status().update.as_ref());
    let catalogues = jarvis.catalogues();
    let sink: CommandSink = to_core(Arc::clone(jarvis.orchestrator()), "tray");
    let exit = app.clone();
    let actions = Arc::new(Actions::new(
        lang,
        Arc::clone(&catalogues),
        listen,
        sink,
        Box::new(move || exit.exit(0)),
    ));

    let Built {
        menu: tray_menu,
        listen: listen_item,
        install: install_item,
        items,
        install_shown,
    } = build_menu(app, &catalogues, lang, listen, waits)?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&tray_menu)
        .tooltip(menu::tooltip(&catalogues, lang, listen)?)
        // The left click opens the main window; the menu is the right
        // click's (Windows, macOS; Linux shows it on any click).
        .show_menu_on_left_click(false)
        .on_menu_event({
            let actions = Arc::clone(&actions);
            move |_app, event| {
                // Every menu of the application comes here.
                if let Some(item) = Item::from_id(&event.id().0) {
                    actions.run(item);
                }
            }
        })
        .on_tray_icon_event({
            let actions = Arc::clone(&actions);
            move |_icon, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    actions.run(Item::Open);
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    } else {
        tracing::warn!("no icon for the tray: the bundle's icons are missing");
    }
    // On Linux, `libappindicator-sys` panics when it finds no
    // AppIndicator library (`libayatana-appindicator3.so.1`): Jarvis then
    // runs without its icon rather than not at all. The panic is logged by
    // the panic hook; nothing else reads the library afterwards.
    let icon = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| builder.build(app)))
        .map_err(|_panic| anyhow::anyhow!("no AppIndicator library on this system"))??;

    let cancel = CancellationToken::new();
    let shown = Arc::new(NativeShown {
        app: app.clone(),
        listen: listen_item,
        icon: icon.clone(),
        menu: tray_menu,
        install: install_item,
        items,
        install_shown,
    });
    let status = Arc::clone(jarvis);
    let following = follow(
        events,
        move || Seen {
            listen: status.orchestrator().listen_state(),
            update_waits: update_waits(status.status().update.as_ref()),
            language: status.bus().language(),
        },
        actions,
        shown,
    );
    let stopped = cancel.clone();
    tauri::async_runtime::spawn(async move {
        tokio::select! {
            () = stopped.cancelled() => {}
            () = following => {}
        }
    });
    app.manage(Tray {
        _icon: icon,
        _follow: cancel.drop_guard(),
    });
    Ok(())
}
