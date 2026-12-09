//! A plugin shows a popup (JAR-169, ADR-0067): only a surface it declares in
//! `[[front.popups]]`, only while it runs, and only data that passes the
//! checks of its surface.

use jarvis_protocol::{PluginId, PluginState, PopupError, PopupId, PopupSurface, PrivacyNote};

use super::PluginHost;

impl PluginHost {
    /// Shows `surface` as the popup `declared` of `plugin_id` and returns its
    /// id; `popup.shown` follows, and `popup.close` or
    /// [`EventBus::close_popup`](crate::EventBus::close_popup) ends it.
    ///
    /// # Errors
    ///
    /// [`PopupError`]: the plugin is unknown or not running, it declares no
    /// popup `declared`, the surface is not the declared one, or its data
    /// breaks a rule of [`PopupSurface::check`].
    pub fn show_popup(
        &self,
        plugin_id: &PluginId,
        declared: &str,
        surface: PopupSurface,
        privacy: PrivacyNote,
    ) -> Result<PopupId, PopupError> {
        {
            let plugins = self.inner.plugins.lock();
            let entry = plugins
                .get(plugin_id)
                .ok_or_else(|| PopupError::UnknownPlugin(plugin_id.to_string()))?;
            if entry.state != PluginState::Running {
                return Err(PopupError::NotRunning(plugin_id.to_string()));
            }
            let popup = entry
                .plugin
                .manifest
                .front
                .as_ref()
                .and_then(|front| front.popups.iter().find(|p| p.id == declared))
                .ok_or_else(|| PopupError::NotDeclared {
                    plugin: plugin_id.to_string(),
                    popup: declared.to_owned(),
                })?;
            if popup.surface != surface.kind() {
                return Err(PopupError::WrongSurface {
                    popup: declared.to_owned(),
                    declared: popup.surface,
                    given: surface.kind(),
                });
            }
        }
        surface.check()?;
        Ok(self
            .inner
            .bus
            .show_popup(plugin_id.clone(), surface, privacy))
    }
}
