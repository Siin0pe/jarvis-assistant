//! The HUD's theme (`theme.select`, JAR-149): applied by the HUD, kept by
//! the bus for `status`, recorded in `config.toml` for the next start.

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
    /// [`CommandError::UnknownPlugin`] for a plugin's colors: plugins'
    /// themes are not applied yet, so none has one to give.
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
        let _one_at_a_time = self.settings_write.lock().await;
        let theme = self.bus.theme();
        if let Err(failure) = self.save(move |store| store.save_theme(&theme)).await {
            tracing::error!(error = %failure, "cannot record the theme");
            let language = self.shared.lock().config.settings.language;
            self.bus.notify(
                NoticeLevel::Warning,
                theme_not_recorded(language),
                Delivery::Shown,
            );
        }
    }
}

/// The notice of a theme that applies now but will not survive a restart.
fn theme_not_recorded(lang: Lang) -> String {
    match lang {
        Lang::Fr => "Le thème est appliqué, mais il sera perdu au prochain démarrage.".to_owned(),
        Lang::En => "The theme applies, but it will be lost at the next start.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_that_cannot_be_saved_says_so_in_the_users_language() {
        assert_eq!(
            theme_not_recorded(Lang::Fr),
            "Le thème est appliqué, mais il sera perdu au prochain démarrage."
        );
        assert_eq!(
            theme_not_recorded(Lang::En),
            "The theme applies, but it will be lost at the next start."
        );
    }
}
