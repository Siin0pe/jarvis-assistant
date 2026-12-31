//! The plugin host's place in the composition root (ADR-0060): the
//! build's plugins loaded, and what could not be, told to the user.

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_core::{ConnectionHost, Delivery, EventBus, Orchestrator, PluginHost, ToolRegistry};
use jarvis_protocol::{
    CatalogueError, Catalogues, Engine, Lang, NoticeLevel, PluginAccounts, PluginId, PluginStore,
    PluginTokens,
};

use crate::builtin_plugins::{self, PluginSources};
use crate::plugin_windows::PluginWindows;

/// What the plugin host is built from, taken from `assemble`.
pub(super) struct HostPorts<'a> {
    pub(super) sources: &'a PluginSources,
    /// Each plugin on or off, as `config.toml` records.
    pub(super) choices: &'a BTreeMap<PluginId, bool>,
    pub(super) engine: Arc<dyn Engine>,
    pub(super) registry: Arc<ToolRegistry>,
    pub(super) bus: &'a EventBus,
    pub(super) store: Arc<dyn PluginStore>,
    pub(super) orchestrator: &'a Arc<Orchestrator>,
    pub(super) catalogues: &'a Catalogues,
    pub(super) language: Lang,
    pub(super) connections: &'a ConnectionHost,
}

/// The host of the plugins read from `sources`, each on or off as `choices`
/// records, and the folders of their window pages. A plugin that cannot be
/// read never stops Jarvis: it is left out and a notice says which (spec
/// §6.4).
pub(super) fn plugin_host(ports: HostPorts<'_>) -> (PluginHost, PluginWindows) {
    let HostPorts {
        sources,
        choices,
        engine,
        registry,
        bus,
        store,
        orchestrator,
        catalogues,
        language,
        connections,
    } = ports;
    let notice = |text| bus.notify(NoticeLevel::Error, text, Delivery::Shown);
    let show = |text: Result<String, CatalogueError>| match text {
        Ok(text) => notice(text),
        Err(err) => tracing::error!(error = %err, "a plugin notice cannot be written"),
    };
    let loaded = builtin_plugins::load(sources, choices).unwrap_or_else(|err| {
        tracing::error!(error = %err, "no plugin: their folder cannot be read");
        show(texts::no_plugins(catalogues, language));
        builtin_plugins::Loaded::default()
    });
    for folder in &loaded.refused {
        show(texts::refused(catalogues, language, folder));
    }
    for plugin in &loaded.plugins {
        connections.register_plugin_accounts(
            &plugin.manifest.plugin.id,
            plugin.team,
            plugin.manifest.accounts.clone(),
        );
    }
    let orchestrator = Arc::clone(orchestrator);
    let accounts: Arc<dyn PluginAccounts> = Arc::new(connections.clone());
    let host = PluginHost::new(
        engine,
        registry,
        bus.clone(),
        store,
        Arc::new(move || orchestrator.voice_output()),
        loaded.plugins,
    )
    .with_accounts(PluginTokens::new(accounts));
    (host, loaded.windows)
}

mod texts {
    use jarvis_protocol::{CatalogueError, Catalogues, Lang, MessageArgs};

    /// The notice for the plugin folder `folder` that could not be loaded.
    ///
    /// # Errors
    ///
    /// [`CatalogueError`] when the message is missing or cannot be formatted.
    pub(super) fn refused(
        catalogues: &Catalogues,
        lang: Lang,
        folder: &str,
    ) -> Result<String, CatalogueError> {
        let args = MessageArgs::new().text("folder", folder);
        catalogues.format(lang, "plugin-refused", &args)
    }

    /// The notice when the plugins' folder could not be read.
    ///
    /// # Errors
    ///
    /// [`CatalogueError`] when the message is missing or cannot be formatted.
    pub(super) fn no_plugins(
        catalogues: &Catalogues,
        lang: Lang,
    ) -> Result<String, CatalogueError> {
        catalogues.format(lang, "plugin-none", &MessageArgs::new())
    }
}

#[cfg(test)]
mod tests {
    use super::texts;
    use jarvis_protocol::Lang;

    #[test]
    fn the_plugin_notices_are_in_both_languages() {
        let catalogues = crate::i18n::catalogues().unwrap();
        assert_eq!(
            texts::refused(&catalogues, Lang::Fr, "broken").unwrap(),
            "Je n'ai pas pu charger la fonction du dossier broken."
        );
        assert_eq!(
            texts::refused(&catalogues, Lang::En, "broken").unwrap(),
            "I could not load the plugin in the folder broken."
        );
        assert_eq!(
            texts::no_plugins(&catalogues, Lang::Fr).unwrap(),
            "Je n'ai pas pu lire le dossier des fonctions."
        );
        assert_eq!(
            texts::no_plugins(&catalogues, Lang::En).unwrap(),
            "I could not read the plugins' folder."
        );
    }
}
