//! [`GlobalKeys`] over `tauri-plugin-global-shortcut`, registered from Rust:
//! the HUD never calls the plugin, so the capabilities grant it nothing.

use anyhow::Context;
use tauri::{AppHandle, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use super::{GlobalKeys, OnPress};

/// The plugin, added to the application.
#[derive(Debug)]
pub(crate) struct PluginKeys<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> PluginKeys<R> {
    /// Adds the plugin to `app`.
    ///
    /// # Errors
    ///
    /// When the plugin cannot start: the system's shortcuts cannot be
    /// opened.
    pub(crate) fn open(app: &AppHandle<R>) -> anyhow::Result<Self> {
        app.plugin(tauri_plugin_global_shortcut::Builder::new().build())
            .context("cannot open the system's shortcuts")?;
        Ok(Self { app: app.clone() })
    }
}

impl<R: Runtime> GlobalKeys for PluginKeys<R> {
    fn register(&self, keys: &str, on_press: OnPress) -> anyhow::Result<()> {
        self.app
            .global_shortcut()
            .on_shortcut(keys, move |_, _, event| {
                if event.state == ShortcutState::Pressed {
                    on_press();
                }
            })
            .with_context(|| format!("cannot register {keys}"))
    }
}
