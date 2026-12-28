//! What `config.toml` gives the assembly: the system's time zone for the
//! system prompt, the theme the HUD starts on, and the store that records in it.

use std::path::Path;

use anyhow::Context as _;
use jarvis_protocol::{CoreSettings, Lang, Theme};
use jarvis_storage::{Config, ConfigStore, Secrets};

/// A first launch, with no `config.toml` yet, takes the system's language
/// for the journey's first screen; returns whether it changed and must be
/// recorded.
pub(super) fn preselect_language(settings: &mut CoreSettings, fresh: bool, system: Lang) -> bool {
    if !fresh || settings.language == system {
        return false;
    }
    settings.language = system;
    true
}

/// The system's IANA time zone, for the date and time of the system prompt.
///
/// # Errors
///
/// When the system has no time zone, or it has no IANA name.
pub(super) fn system_time_zone() -> anyhow::Result<String> {
    let zone = jiff::tz::TimeZone::try_system().context("system time zone: cannot read it")?;
    zone.iana_name()
        .map(str::to_owned)
        .context("system time zone: it has no IANA name")
}

/// The recorded theme without a plugin's colors: `theme.select` refuses them
/// until plugins' themes are applied, so a hand-written one is not shown
/// either.
pub(super) fn shown_theme(config: &Config) -> Theme {
    let mut theme = config.theme.clone();
    if let Some(plugin) = theme.plugin_id.take() {
        tracing::warn!(%plugin, "a plugin's theme is ignored: not applied yet");
    }
    theme
}

/// The store that records in `file`. The plugins' secrets go to the system
/// credential store; without one, a plugin's secret setting is refused,
/// never kept in a file.
pub(super) fn config_store(file: &Path) -> ConfigStore {
    match Secrets::system() {
        Ok(secrets) => ConfigStore::new(file).with_secrets(secrets),
        Err(err) => {
            tracing::warn!(error = %err, "no credential store: the plugins' secrets cannot be kept");
            ConfigStore::new(file)
        }
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{Appearance, PluginId};

    use super::*;

    #[test]
    fn a_plugins_theme_is_ignored_and_the_jarvis_colors_kept() {
        let config = Config {
            theme: Theme {
                plugin_id: Some(PluginId::new("jarvis.study")),
                appearance: Appearance::Light,
            },
            ..Config::default()
        };
        assert_eq!(
            shown_theme(&config),
            Theme {
                plugin_id: None,
                appearance: Appearance::Light,
            }
        );
    }

    #[test]
    fn a_theme_without_a_plugin_is_kept() {
        assert_eq!(shown_theme(&Config::default()), Theme::default());
    }

    #[test]
    fn a_first_launch_takes_the_systems_language_only_when_it_differs() {
        let mut settings = CoreSettings::default();
        assert!(preselect_language(&mut settings, true, Lang::En));
        assert_eq!(settings.language, Lang::En);

        let mut same = CoreSettings::default();
        assert!(!preselect_language(&mut same, true, Lang::Fr));
        assert_eq!(same.language, Lang::Fr);

        let mut recorded = CoreSettings {
            language: Lang::En,
            ..CoreSettings::default()
        };
        assert!(!preselect_language(&mut recorded, false, Lang::Fr));
        assert_eq!(recorded.language, Lang::En);
    }
}
