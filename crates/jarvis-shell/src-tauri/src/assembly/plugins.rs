//! The plugin host's place in the composition root (ADR-0060): the
//! build's plugins loaded, and what could not be, told to the user.

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_core::{Delivery, EventBus, Orchestrator, PluginHost, ToolRegistry};
use jarvis_protocol::{Engine, Lang, NoticeLevel, PluginId, PluginStore};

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
    pub(super) language: Lang,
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
        language,
    } = ports;
    let notice = |text| bus.notify(NoticeLevel::Error, text, Delivery::Shown);
    let loaded = builtin_plugins::load(sources, choices).unwrap_or_else(|err| {
        tracing::error!(error = %err, "no plugin: their folder cannot be read");
        notice(texts::no_plugins(language));
        builtin_plugins::Loaded::default()
    });
    for folder in &loaded.refused {
        notice(texts::refused(language, folder));
    }
    let orchestrator = Arc::clone(orchestrator);
    let host = PluginHost::new(
        engine,
        registry,
        bus.clone(),
        store,
        language,
        Arc::new(move || orchestrator.voice_output()),
        loaded.plugins,
    );
    (host, loaded.windows)
}

mod texts {
    use jarvis_protocol::Lang;

    pub(super) fn refused(lang: Lang, folder: &str) -> String {
        match lang {
            Lang::Fr => format!("Je n'ai pas pu charger la fonction du dossier {folder}."),
            Lang::En => format!("I could not load the plugin in the folder {folder}."),
        }
    }

    pub(super) fn no_plugins(lang: Lang) -> String {
        match lang {
            Lang::Fr => "Je n'ai pas pu lire le dossier des fonctions.".to_owned(),
            Lang::En => "I could not read the plugins' folder.".to_owned(),
        }
    }
}
