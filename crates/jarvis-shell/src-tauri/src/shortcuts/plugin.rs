//! [`GlobalKeys`] over `tauri-plugin-global-shortcut`, registered from Rust:
//! the HUD never calls the plugin, so the capabilities grant it nothing.

use anyhow::{Context, bail};
use tauri::{AppHandle, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use super::contract::SessionKeys;
use super::keys::Keys;
use super::ports::{GlobalKeys, OnPress};
use super::system::SystemSession;

/// The plugin, added to the application.
#[derive(Debug)]
pub(crate) struct PluginKeys<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> PluginKeys<R> {
    /// Adds the plugin to `app`, when the session has global shortcuts.
    ///
    /// # Errors
    ///
    /// When the session has none (a Wayland session, no X server), or the
    /// plugin cannot start.
    pub(crate) fn open(app: &AppHandle<R>) -> anyhow::Result<Self> {
        // Checked first: there, the plugin would register nothing and still
        // answer `Ok` (see `linux`).
        if let Some(reason) = SystemSession::unavailable() {
            bail!("{reason}");
        }
        app.plugin(tauri_plugin_global_shortcut::Builder::new().build())
            .context("cannot open the system's shortcuts")?;
        Ok(Self { app: app.clone() })
    }
}

impl<R: Runtime> GlobalKeys for PluginKeys<R> {
    fn register(&self, keys: Keys, on_press: OnPress) -> anyhow::Result<()> {
        self.app
            .global_shortcut()
            .on_shortcut(keys, move |_, _, event| {
                if event.state == ShortcutState::Pressed {
                    on_press();
                }
            })
            .with_context(|| format!("cannot register {keys}"))
    }

    fn unregister(&self, keys: Keys) -> anyhow::Result<()> {
        self.app
            .global_shortcut()
            .unregister(keys)
            .with_context(|| format!("cannot release {keys}"))
    }
}
