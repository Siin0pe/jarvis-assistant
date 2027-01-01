//! The build's plugins, ready for the core's `PluginHost`
//! (ADR-0237): their manifests and skills read by `jarvis-storage`, each MCP
//! server's program found beside Jarvis, and the user's choice applied.
//!
//! A server is a program of the build: the manifest names it, never a path,
//! and it must be a file that resolves inside the programs' folder itself. A
//! plugin whose program is missing or leads elsewhere is refused whole.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jarvis_core::BuiltinPlugin;
use jarvis_plugins::StdioLauncher;
use jarvis_protocol::{McpLauncher, McpServerSpec, PluginEngineSpec, PluginId};
use jarvis_storage::{PluginFolder, plugins};
use soft_canonicalize::soft_canonicalize;

use crate::plugin_windows::PluginWindows;

/// Environment variable naming the plugins' folder, for a development build
/// only: a release reads the folder shipped with it (ADR-0237).
pub(crate) const PLUGINS_DIR_ENV: &str = "JARVIS_PLUGINS_DIR";

/// Where Jarvis's plugins are, and how their servers start.
#[derive(Clone)]
pub struct PluginSources {
    /// The folder of the plugins' folders (manifests and skills); `None`
    /// when this build has none to read.
    pub manifests: Option<PathBuf>,
    /// The folder of the servers' programs: the one Jarvis's executable is
    /// in, where Tauri puts a sidecar (spec §6.8).
    pub programs: PathBuf,
    /// Starts a server.
    pub launcher: Arc<dyn McpLauncher>,
}

impl PluginSources {
    /// No plugin: no folder to read.
    #[must_use]
    pub fn none() -> Self {
        Self {
            manifests: None,
            programs: PathBuf::new(),
            launcher: Arc::new(StdioLauncher),
        }
    }
}

impl std::fmt::Debug for PluginSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginSources")
            .field("manifests", &self.manifests)
            .field("programs", &self.programs)
            .finish_non_exhaustive()
    }
}

/// The plugins' folder: `dev_override` in a development build when it is
/// set, else `plugins/` of the application's resources. A release never
/// reads the variable: whatever starts Jarvis sets it, and a manifest says
/// what the permission gate lets a tool do.
pub(crate) fn manifests_folder(
    development: bool,
    dev_override: Option<std::ffi::OsString>,
    resources: Option<PathBuf>,
) -> Option<PathBuf> {
    match dev_override.filter(|path| development && !path.is_empty()) {
        Some(path) => Some(PathBuf::from(path)),
        None => resources.map(|resources| resources.join("plugins")),
    }
}

/// What [`load`] found.
#[derive(Debug, Default)]
pub(crate) struct Loaded {
    /// The plugins for the host.
    pub(crate) plugins: Vec<BuiltinPlugin>,
    /// The folders refused, by name: the user is told.
    pub(crate) refused: Vec<String>,
    /// The folders of the loaded plugins' window pages, which the HUD
    /// serves.
    pub(crate) windows: PluginWindows,
}

/// Reads the plugins of `sources`, each on or off as `choices` records it,
/// else as its manifest's `defaultEnabled` says. A refused plugin is logged
/// and named in [`Loaded::refused`]; the others are loaded. A folder holding
/// no manifest is no plugin: logged only, the user is not told. Blocking
/// file I/O.
///
/// # Errors
///
/// When the plugins' folder exists but cannot be listed.
pub(crate) fn load(
    sources: &PluginSources,
    choices: &BTreeMap<PluginId, bool>,
) -> jarvis_storage::Result<Loaded> {
    let Some(manifests) = &sources.manifests else {
        return Ok(Loaded::default());
    };
    let found = plugins::read(manifests)?;
    let mut loaded = Loaded::default();
    for folder in found.without_manifest {
        tracing::info!(%folder, "folder without a plugin manifest left out");
    }
    for refused in found.refused {
        tracing::warn!(folder = %refused.folder, error = %refused.error, "plugin refused");
        loaded.refused.push(refused.folder);
    }
    let mut served = Vec::new();
    for plugin in found.plugins {
        let folder = plugin.folder.clone();
        match builtin(plugin, &sources.programs, choices) {
            Ok(plugin) => {
                served.push(folder);
                loaded.plugins.push(plugin);
            }
            Err(program) => {
                tracing::warn!(%folder, %program, "plugin refused: its program is not beside Jarvis");
                loaded.refused.push(folder);
            }
        }
    }
    loaded.windows = PluginWindows::of(
        manifests,
        served
            .iter()
            .map(String::as_str)
            .zip(loaded.plugins.iter().map(|plugin| &plugin.manifest)),
    );
    Ok(loaded)
}

/// The host's view of `plugin`.
///
/// # Errors
///
/// The name of a server's program that cannot be used.
fn builtin(
    plugin: PluginFolder,
    programs: &Path,
    choices: &BTreeMap<PluginId, bool>,
) -> Result<BuiltinPlugin, String> {
    let PluginFolder {
        manifest,
        skills,
        icon_svg,
        ..
    } = plugin;
    let id = manifest.plugin.id.clone();
    let enabled = choices
        .get(&id)
        .copied()
        .unwrap_or(manifest.plugin.default_enabled);
    let engine = match &manifest.engine {
        None => None,
        Some(surface) => {
            let servers = surface
                .mcp
                .iter()
                .map(|server| {
                    Ok(McpServerSpec {
                        name: server.name.clone(),
                        prepare_cards: surface.prepare_cards.unwrap_or(false),
                        home_read: manifest.home.as_ref().and_then(|home| home.read.clone()),
                        command: program(programs, &server.bin)
                            .ok_or_else(|| server.bin.clone())?,
                        args: Vec::new(),
                        env: Vec::new(),
                        accounts: None,
                    })
                })
                .collect::<Result<_, String>>()?;
            Some(PluginEngineSpec {
                plugin_id: id,
                servers,
                skills,
                tools: surface.tools.clone(),
            })
        }
    };
    Ok(BuiltinPlugin {
        manifest,
        engine,
        enabled,
        icon_svg,
        team: true,
    })
}

/// The resolved path of the program `bin` of `folder`, `None` unless it is a
/// file of that very folder: not missing, not a link elsewhere. The manifest
/// already refused a name with a separator or a dot.
fn program(folder: &Path, bin: &str) -> Option<String> {
    let folder = soft_canonicalize(folder).ok()?;
    let name = format!("{bin}{}", std::env::consts::EXE_SUFFIX);
    let path = soft_canonicalize(folder.join(name)).ok()?;
    if path.parent() != Some(folder.as_path()) || !path.is_file() {
        return None;
    }
    path.into_string().ok()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{
        Arc, BTreeMap, Loaded, Path, PathBuf, PluginId, PluginSources, StdioLauncher, load,
        manifests_folder,
    };

    /// A plugins' folder with one plugin per `(id, bin, defaultEnabled)`, and
    /// a programs' folder holding `jarvis-here`.
    fn sources(plugins: &[(&str, &str, bool)]) -> (tempfile::TempDir, PluginSources) {
        let temp = tempfile::tempdir().unwrap();
        let manifests = temp.path().join("plugins");
        let programs = temp.path().join("bin");
        fs::create_dir_all(&programs).unwrap();
        let here = format!("jarvis-here{}", std::env::consts::EXE_SUFFIX);
        fs::write(programs.join(here), "").unwrap();
        for (id, bin, on) in plugins {
            write_plugin(&manifests.join(id), id, bin, *on);
        }
        let sources = PluginSources {
            manifests: Some(manifests),
            programs,
            launcher: Arc::new(StdioLauncher),
        };
        (temp, sources)
    }

    /// A plugin's folder `dir`: its manifest, with one server running `bin`.
    fn write_plugin(dir: &Path, id: &str, bin: &str, on: bool) {
        fs::create_dir_all(dir).unwrap();
        fs::write(
            dir.join("jarvis-plugin.toml"),
            format!(
                "[plugin]\nid = \"{id}\"\nname = \"N\"\ndescription = \"D\"\n\
                 version = \"0.1.0\"\napi = \"1\"\ndefaultEnabled = {on}\n\
                 [engine]\nmcp = [{{ name = \"main\", bin = \"{bin}\" }}]\n\
                 tools = [{{ name = \"x.read\", effect = {{ changes = false, reversible = true, leaves = false, ask = \"never\" }} }}]\n"
            ),
        )
        .unwrap();
    }

    fn enabled(loaded: &Loaded) -> Vec<(&str, bool)> {
        loaded
            .plugins
            .iter()
            .map(|p| (p.manifest.plugin.id.as_str(), p.enabled))
            .collect()
    }

    #[test]
    fn the_users_choice_wins_over_the_manifest() {
        let (_temp, sources) = sources(&[
            ("jarvis.a", "jarvis-here", true),
            ("jarvis.b", "jarvis-here", false),
            ("jarvis.c", "jarvis-here", true),
        ]);
        let choices = [
            (PluginId::new("jarvis.a"), false),
            (PluginId::new("jarvis.b"), true),
        ]
        .into();

        let loaded = load(&sources, &choices).unwrap();

        assert_eq!(
            enabled(&loaded),
            [("jarvis.a", false), ("jarvis.b", true), ("jarvis.c", true)]
        );
    }

    #[test]
    fn a_server_runs_the_program_beside_jarvis_with_its_policies() {
        let (_temp, sources) = sources(&[("jarvis.a", "jarvis-here", true)]);

        let loaded = load(&sources, &BTreeMap::new()).unwrap();

        let engine = loaded.plugins[0].engine.as_ref().unwrap();
        let command = Path::new(&engine.servers[0].command);
        assert!(command.is_absolute(), "{}", command.display());
        assert_eq!(command.file_stem().unwrap(), "jarvis-here");
        assert_eq!(engine.tools[0].name, "x.read");
        assert!(!engine.tools[0].effect.changes);
    }

    #[test]
    fn a_plugin_without_its_program_is_refused() {
        let (_temp, sources) = sources(&[
            ("jarvis.a", "jarvis-here", true),
            ("jarvis.gone", "jarvis-gone", true),
        ]);

        let loaded = load(&sources, &BTreeMap::new()).unwrap();

        assert_eq!(enabled(&loaded), [("jarvis.a", true)]);
        assert_eq!(loaded.refused, ["jarvis.gone"]);
    }

    #[test]
    fn a_plugin_keeps_the_text_of_its_icon() {
        let (_temp, sources) = sources(&[("jarvis.a", "jarvis-here", true)]);
        let dir = sources.manifests.clone().unwrap().join("jarvis.a");
        let manifest = fs::read_to_string(dir.join("jarvis-plugin.toml")).unwrap();
        let iconed = manifest.replace("[engine]", "icon = \"icon.svg\"\n[engine]");
        fs::write(dir.join("jarvis-plugin.toml"), iconed).unwrap();
        fs::write(dir.join("icon.svg"), "<svg/>").unwrap();

        let loaded = load(&sources, &BTreeMap::new()).unwrap();

        assert_eq!(loaded.plugins[0].icon_svg.as_deref(), Some("<svg/>"));
    }

    /// A folder without a manifest beside the plugins, such as a plugin's
    /// data folder, loads nothing and refuses nothing: the user is not told.
    #[test]
    fn a_folder_without_a_manifest_is_not_refused() {
        let (_temp, sources) = sources(&[("jarvis.a", "jarvis-here", true)]);
        let manifests = sources.manifests.clone().unwrap();
        let data = manifests.join("jarvis.reminders");
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("reminders.json"), "{}").unwrap();

        let loaded = load(&sources, &BTreeMap::new()).unwrap();

        assert_eq!(enabled(&loaded), [("jarvis.a", true)]);
        assert!(loaded.refused.is_empty(), "{:?}", loaded.refused);
    }

    /// An installation in the data folder whose `plugins/` holds the build's
    /// plugins beside `jarvis.reminders/`, the reminders' data. Started as
    /// Jarvis starts (the data folder created, then the plugins read), every
    /// plugin loads, none is refused, and the reminders' file is in
    /// `plugin-data/`, unchanged.
    #[test]
    fn a_start_over_reminders_kept_in_the_plugins_folder_loads_every_plugin() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("Jarvis");
        let manifests = root.join("plugins");
        for (folder, id, bin) in [
            ("reminders", "jarvis.reminders", "jarvis-reminders"),
            ("websearch", "jarvis.websearch", "jarvis-websearch"),
        ] {
            write_plugin(&manifests.join(folder), id, bin, true);
            let program = format!("{bin}{}", std::env::consts::EXE_SUFFIX);
            fs::write(root.join(program), "").unwrap();
        }
        let reminders = r#"{"version":1,"reminders":[{"id":1,"text":"Appeler"}]}"#;
        let data = manifests.join("jarvis.reminders");
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("reminders.json"), reminders).unwrap();
        let sources = PluginSources {
            manifests: Some(manifests),
            programs: root.clone(),
            launcher: Arc::new(StdioLauncher),
        };
        let dir = jarvis_storage::DataDir::new(&root);

        dir.create().unwrap();
        let loaded = load(&sources, &BTreeMap::new()).unwrap();

        assert!(loaded.refused.is_empty(), "{:?}", loaded.refused);
        assert_eq!(
            enabled(&loaded),
            [("jarvis.reminders", true), ("jarvis.websearch", true)]
        );
        let kept = dir
            .plugin_data(&PluginId::new("jarvis.reminders"))
            .join("reminders.json");
        assert_eq!(fs::read_to_string(kept).unwrap(), reminders);
        assert!(
            !data.exists(),
            "the reminders are still in the plugins' folder"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_is_a_link_elsewhere_is_refused() {
        let (temp, sources) = sources(&[("jarvis.a", "jarvis-link", true)]);
        let elsewhere = temp.path().join("elsewhere");
        fs::write(&elsewhere, "").unwrap();
        std::os::unix::fs::symlink(&elsewhere, sources.programs.join("jarvis-link")).unwrap();

        let loaded = load(&sources, &BTreeMap::new()).unwrap();

        assert_eq!(loaded.refused, ["jarvis.a"]);
    }

    #[test]
    fn only_a_development_build_reads_the_override() {
        let resources = Some(PathBuf::from("res"));
        let shipped = Some(Path::new("res").join("plugins"));
        let dev = Some(std::ffi::OsString::from("mine"));
        assert_eq!(
            manifests_folder(true, dev.clone(), resources.clone()),
            Some(PathBuf::from("mine"))
        );
        assert_eq!(manifests_folder(false, dev, resources.clone()), shipped);
        assert_eq!(
            manifests_folder(true, Some(std::ffi::OsString::new()), resources),
            shipped
        );
        assert_eq!(manifests_folder(true, None, None), None);
    }
}
