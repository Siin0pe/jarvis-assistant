//! The HUD's theme (`theme.select`, JAR-149): applied by the HUD, kept by
//! the bus for `status`, recorded in `config.toml` for the next start.

use std::sync::Arc;

use jarvis_protocol::{CommandError, Event, Lang, NoticeLevel, Theme};

use super::Orchestrator;
use crate::events::Delivery;

impl Orchestrator {
    /// Uses `theme` (`theme.select`): `theme.changed` goes out at once,
    /// then the theme is recorded. It stands whatever happens to the file:
    /// a failed record is logged and shown as a notice.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownPlugin`] for a plugin's colors: no plugin
    /// runs yet (the plugin host is JAR-7), so none has a theme to give.
    pub async fn select_theme(&self, theme: Theme) -> Result<(), CommandError> {
        if let Some(plugin_id) = theme.plugin_id {
            return Err(CommandError::UnknownPlugin { plugin_id });
        }
        self.bus.publish(None, Event::ThemeChanged { theme });
        self.record_theme().await;
        Ok(())
    }

    /// Records the theme in use, one record at a time, each of the theme in
    /// use when it starts: the file never ends on an older one.
    async fn record_theme(&self) {
        let _one_at_a_time = self.theme_write.lock().await;
        let theme = self.bus.theme();
        let store = Arc::clone(&self.settings);
        let saved = tokio::task::spawn_blocking(move || store.save_theme(&theme)).await;
        let failure = match saved {
            Ok(Ok(())) => return,
            Ok(Err(err)) => err.to_string(),
            Err(err) => err.to_string(),
        };
        tracing::error!(error = %failure, "cannot record the theme");
        let language = self.shared.lock().config.settings.language;
        self.bus.notify(
            NoticeLevel::Warning,
            theme_not_recorded(language),
            Delivery::Shown,
        );
    }
}

/// The notice of a theme that applies now but will not survive a restart.
fn theme_not_recorded(lang: Lang) -> String {
    match lang {
        Lang::Fr => "Le thème est appliqué, mais je n'ai pas pu l'enregistrer.".to_owned(),
        Lang::En => "The theme applies, but I could not save it.".to_owned(),
    }
}
