//! The composition root (JAR-62, ADR-0022): the shell reads the
//! configuration and the storage, builds the model server, and plugs the
//! adapters into the core's ports to make one [`Jarvis`].
//!
//! Required for a text turn, so the start fails and names it when it is
//! missing: the data folder, `config.toml`, `jarvis.db`, the llama-server
//! program, a model profile with its files, and the system time zone.
//! Installed in the background: the models of `models.lock` the
//! application needs ([`ModelInstaller`], JAR-37), whose progress shows as
//! `models.state`, and the updates of Jarvis ([`UpdateManager`], JAR-36),
//! shown as `update.state`. Optional: the voice ([`VoiceServiceClient`], JAR-110),
//! started in the background, whose failure shows as `voice.health` and leaves typed
//! requests working; the build's plugins ([`PluginHost`], JAR-175), a
//! broken one refused with a notice; and, off until a feature needs them,
//! the secrets. None of them is replaced by a fake: each stand-in says what
//! is missing.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, bail};
use jarvis_core::{
    EventBus, JourneyHost, LanguageGate, Memory, ModelInstaller, Onboarding, Orchestrator,
    OrchestratorConfig, OrchestratorPorts, PermissionGate, PluginHost, ProfileManager, Profiles,
    SessionManager, StatusBoard, Telemetry, ToolRegistry, UpdateManager,
};
use jarvis_model::{Launcher, LlamaServerConfig, LlamaServerManager};
use jarvis_protocol::{
    Command, CommandOutcome, CoreSettings, CoreStatus, Engine, GpuProbe, ModelServer, ModelStore,
    PermissionSettings, PluginStore, ProfileStore, SettingsStore, Updater, ValidationMode,
    VoiceLink,
};
use jarvis_storage::{
    Config, ConfigPermissions, ConfigStore, DataDir, HistoryStore, MemoryBank, load_permissions,
};
use jarvis_voice::{VoiceParts, VoiceServiceClient};

use crate::builtin_plugins::PluginSources;
use crate::clock::SystemClock;
use crate::gpu;
use crate::routing::try_route;
use crate::system_paths::{SystemPaths, default_protected_folders};
use engine::agent_loop;
use plugins::plugin_host;
use updates::update_manager;

mod engine;
mod journey;
mod plugins;
mod sidecar;
mod telemetry;
mod updates;

/// Environment variable naming the llama-server program, for a development
/// build: a release ships it next to Jarvis, as a Tauri sidecar (spec §6.8).
pub const LLAMA_SERVER_ENV: &str = "JARVIS_LLAMA_SERVER";

/// The llama-server program: [`LLAMA_SERVER_ENV`] when set and not empty,
/// else `llama-server` next to the Jarvis executable, where Tauri puts a
/// sidecar.
///
/// # Errors
///
/// When the Jarvis executable cannot be located.
pub fn llama_server_program() -> anyhow::Result<PathBuf> {
    let from_env = std::env::var_os(LLAMA_SERVER_ENV);
    Ok(sidecar::llama_server_in(from_env.as_deref(), &exe_dir()?))
}

/// The folder of the executable, where Tauri puts the sidecars.
pub(crate) fn exe_dir() -> anyhow::Result<PathBuf> {
    let exe = std::env::current_exe().context("cannot locate the Jarvis executable")?;
    exe.parent()
        .map(Path::to_path_buf)
        .context("the Jarvis executable has no parent folder")
}

/// Jarvis assembled: the orchestrator that runs the turns, the bus of its
/// events, and the model server it talks to.
pub struct Jarvis {
    orchestrator: Arc<Orchestrator>,
    /// The settings of `config.toml`, as read at start.
    settings: CoreSettings,
    /// Whether `config.toml` said, at start, that the user answered about
    /// the start with the computer (JAR-189).
    autostart_asked: bool,
    /// Every record in `config.toml`.
    store: Arc<ConfigStore>,
    bus: EventBus,
    profiles: Arc<ProfileManager>,
    server: Arc<LlamaServerManager>,
    permissions: PermissionGate,
    /// The conversations, recorded in `jarvis.db`.
    sessions: Arc<SessionManager>,
    /// The long-term memory, flushed at the end (JAR-10).
    memory: Arc<Memory>,
    voice: Arc<VoiceServiceClient>,
    /// Answers `status`.
    status: StatusBoard,
    /// The telemetry and sound levels of a visible HUD (`hud.visibility`).
    telemetry: Telemetry,
    /// The models' installation (`models.download`, `models.pause`).
    models: Arc<ModelInstaller>,
    /// The first-launch journey (`onboarding.*`, JAR-261).
    onboarding: Arc<Onboarding>,
    /// The graphics card's probe, also read once by the journey's machine
    /// step (JAR-262).
    gpu: Arc<dyn GpuProbe>,
    /// What links the journey to the profiles and the installer.
    journey_host: Arc<JourneyHost>,
    /// The updates of Jarvis (`update.check`, `update.install`).
    updates: UpdateManager,
    /// The build's plugins (`plugin.list`, `enable`, `disable`).
    plugins: PluginHost,
}

impl std::fmt::Debug for Jarvis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Jarvis")
            .field("orchestrator", &self.orchestrator)
            .finish_non_exhaustive()
    }
}

impl Jarvis {
    /// Assembles Jarvis on the data folder `data`, with the model server
    /// started by `launcher` from `program`, and the voice chain opened from
    /// `voice` ([`SystemVoice`](jarvis_voice::SystemVoice) on
    /// `<data>/models/`); the models it needs are installed through
    /// `models` ([`ModelsFolder`](jarvis_models::ModelsFolder) on
    /// `<data>/models/`), the plugins read from `plugins`, and the updates
    /// asked of `updater`. Nothing runs
    /// yet: [`start`] starts the installation, the plugins, the voice and the
    /// model.
    ///
    /// [`start`]: Self::start
    ///
    /// # Errors
    ///
    /// When a required service is missing or cannot be read; the message
    /// names it (see the module documentation).
    #[expect(
        clippy::too_many_lines,
        reason = "the one place where the core's parts are wired together"
    )]
    pub fn assemble(
        data: &DataDir,
        program: &Path,
        launcher: Arc<dyn Launcher>,
        voice: Arc<dyn VoiceParts>,
        models: Arc<dyn ModelStore>,
        plugins: &PluginSources,
        updater: Arc<dyn Updater>,
    ) -> anyhow::Result<Self> {
        data.create().context("data folder: cannot create it")?;
        let config_file = data.config_file();
        // Read once: the settings and the theme here, the profiles for the
        // ProfileManager.
        let config = Config::load(&config_file)
            .with_context(|| format!("configuration: cannot read {}", config_file.display()))?;
        let theme = shown_theme(&config);
        let autostart_asked = config.autostart_asked;
        let plugin_choices = config.plugins.clone();
        let onboarding_progress = config.onboarding;
        let custom_model = config.custom_model.clone();
        let (settings, saved_profiles) = config.into_parts();
        // A choice written in the file; a first start seeds the catalogue
        // without writing one, so the journey still records the user's
        // (JAR-261, ADR-0072).
        let profile_chosen = saved_profiles.active.is_some();
        // A first start has no profile: the catalogue, one per card size,
        // and the GGUF file the user brought beside it (JAR-265).
        let manifest = jarvis_models::Manifest::bundled().context("models.lock")?;
        let saved_profiles = jarvis_models::catalogue::or_catalogue(
            saved_profiles,
            &manifest,
            custom_model.as_deref(),
        );
        let (sessions, memory) = open_database(data)?;
        let time_zone = system_time_zone()?;

        if !program.is_file() {
            bail!(
                "model server: llama-server not found at {} (reinstall Jarvis, or set {LLAMA_SERVER_ENV} to its path)",
                program.display()
            );
        }
        let models_dir = data.models_dir();
        let server = Arc::new(
            LlamaServerManager::with_launcher(
                LlamaServerConfig::new(program, &models_dir),
                launcher,
            )
            .context("model server")?,
        );
        // `status` reads the recorded theme before any `theme.select`.
        let bus = EventBus::with_theme(theme);
        // One store for every record in `config.toml`: they are made one at
        // a time.
        let store = Arc::new(ConfigStore::new(&config_file));
        let permissions = permission_gate(data, &bus)?;
        let profiles = ProfileManager::new(
            Arc::clone(&server) as Arc<dyn ModelServer>,
            Arc::clone(&store) as Arc<dyn ProfileStore>,
            saved_profiles,
            bus.clone(),
            settings.language,
        )
        .with_context(|| format!("model profile: {}", config_file.display()))?;
        // A first start seeds the catalogue: its active profile is not a
        // choice, and the journey's `profile.select` records one (JAR-261).
        if !profile_chosen {
            profiles.forget_choice();
        }
        let profiles = Arc::new(profiles);
        // The profile's files, checked now rather than when the model starts
        // in the background. The key is drawn at each launch: none here.
        journey::check_active_profile(&profiles, program, &models_dir)?;

        let registry = Arc::new(ToolRegistry::new(Arc::clone(&plugins.launcher)));
        let (engine, links) = agent_loop(&server, &registry, &permissions, &memory)?;
        let engine: Arc<dyn Engine> = Arc::new(engine);
        let voice = Arc::new(VoiceServiceClient::new(voice));
        let orchestrator = Arc::new(Orchestrator::new(
            OrchestratorPorts {
                engine: Arc::clone(&engine),
                voice: Arc::clone(&voice) as Arc<dyn VoiceLink>,
                profiles: Arc::clone(&profiles) as Arc<dyn Profiles>,
                cards: Arc::new(permissions.clone()),
                settings: Arc::clone(&store) as Arc<dyn SettingsStore>,
                sessions: Arc::clone(&sessions),
                memory: Arc::clone(&memory),
                clock: Arc::new(SystemClock),
            },
            bus.clone(),
            OrchestratorConfig {
                settings: settings.clone(),
                time_zone,
                os: std::env::consts::OS.to_owned(),
            },
        ));
        orchestrator.answer_settings_tools(&links.settings);
        orchestrator.answer_memory_tool(&links.memory);
        let plugins = plugin_host(
            plugins,
            &plugin_choices,
            engine,
            registry,
            &bus,
            Arc::clone(&store) as Arc<dyn PluginStore>,
            &orchestrator,
            settings.language,
        );
        orchestrator.answer_plugins(&plugins, &links.plugins);
        let version = updater.current_version();
        let status = StatusBoard::new(
            bus.clone(),
            Arc::clone(&orchestrator),
            Arc::new(permissions.clone()),
            version,
        );
        let gpu: Arc<dyn GpuProbe> = gpu::system();
        let telemetry = telemetry::of(&bus, &orchestrator, &voice, Arc::clone(&gpu));
        let journey = journey::Journey::assemble(
            &bus,
            &store,
            onboarding_progress,
            &profiles,
            models,
            program,
            &models_dir,
            &manifest,
        );
        Ok(Self {
            updates: update_manager(data, &bus, updater, &orchestrator, &sessions, &memory),
            orchestrator,
            settings,
            autostart_asked,
            store,
            bus,
            profiles,
            server,
            permissions,
            sessions,
            memory,
            voice,
            status,
            telemetry,
            models: journey.installer,
            onboarding: journey.onboarding,
            gpu,
            journey_host: journey.host,
            plugins,
        })
    }

    /// The orchestrator: `turn.submit` and the other commands go to it.
    #[must_use]
    pub fn orchestrator(&self) -> &Arc<Orchestrator> {
        &self.orchestrator
    }

    /// The settings of `config.toml`, as read at start.
    #[must_use]
    pub fn settings(&self) -> &CoreSettings {
        &self.settings
    }

    /// Whether the user had answered, at start, whether Jarvis starts with
    /// the computer.
    pub(crate) fn autostart_asked(&self) -> bool {
        self.autostart_asked
    }

    /// Where a change of the settings is recorded: `config.toml`, one key
    /// at a time.
    #[must_use]
    pub fn settings_store(&self) -> Arc<dyn SettingsStore> {
        Arc::clone(&self.store) as Arc<dyn SettingsStore>
    }

    /// The permission gate: `permission.decide`, `permission.settings` and
    /// `permission.update` go to it (JAR-17).
    #[must_use]
    pub fn permissions(&self) -> &PermissionGate {
        &self.permissions
    }

    /// The telemetry and sound levels of a visible HUD: the shell tells it
    /// when the HUD is shown or hidden.
    #[must_use]
    pub fn telemetry(&self) -> &Telemetry {
        &self.telemetry
    }

    /// Handles `command` if a service of the core owns it, in this order:
    /// `status` and `notice.dismiss`, then the orchestrator's commands (the
    /// settings, the microphones and the theme among them, JAR-149), then
    /// the permission gate's (`permission.*`), then `hud.visibility`, then
    /// `models.download` and `models.pause`, then `update.check` and
    /// `update.install`, then `plugin.list`, `enable` and
    /// `disable`; otherwise gives it back, for the shell's own services (the
    /// shortcuts, JAR-138).
    ///
    /// # Errors
    ///
    /// The command itself, when no service of the core handles it.
    pub async fn handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        try_route(
            &[
                &self.status,
                self.orchestrator.as_ref(),
                &self.permissions,
                &self.telemetry,
                self.models.as_ref(),
                self.onboarding.as_ref(),
                &self.updates,
                &self.plugins,
            ],
            command,
        )
        .await
    }

    /// The core's state now, as `status` answers it.
    #[must_use]
    pub fn status(&self) -> CoreStatus {
        self.status.status()
    }

    /// The event bus: the HUD subscribes to it (JAR-17).
    #[must_use]
    pub fn bus(&self) -> &EventBus {
        &self.bus
    }

    /// Starts the enabled plugins and the models' installation in the
    /// background (`plugin.state`, `models.state`),
    /// relays the model's health and the voice's events to the
    /// orchestrator, then starts the voice and the model on the active
    /// profile, side by side; returns once both are ready, or failed. The
    /// states go to the bus meanwhile: `model.health` (`starting`, `ready`,
    /// `down`), a typed request being refused until the model is ready, and
    /// one `voice.health`. A voice that fails leaves Jarvis usable from the
    /// keyboard. Runs inside the async runtime.
    ///
    /// # Errors
    ///
    /// When the model server does not start; its state is `down` then.
    pub async fn start(&self) -> anyhow::Result<()> {
        // The card, once: the journey's machine step and the tier it
        // proposes (JAR-262).
        self.onboarding.detect_machine(self.gpu.as_ref()).await;
        // The relays run as long as the server and the voice publish.
        drop(self.orchestrator.relay_model_health(self.server.as_ref()));
        drop(self.orchestrator.listen());
        // Returns at once: each plugin starts on its own task.
        self.plugins.start();
        self.models.start().await;
        // The installer follows the profile once the journey lets the
        // language model download.
        self.journey_host.follow_profile(
            &self.bus,
            Arc::clone(&self.onboarding) as Arc<dyn LanguageGate>,
        );
        // Checks now and every 6 hours, on its own task (JAR-36).
        self.updates.start();
        let (_voice, model) = tokio::join!(self.voice.start(&self.settings), self.profiles.start());
        model.context("model server")
    }

    /// At the end of Jarvis: stops the telemetry, closes the conversation (a running turn ends
    /// as interrupted, its partial answer kept), stops the plugins and the model server,
    /// then waits for the last turns and settings to be recorded.
    pub async fn stop(&self) {
        // Nothing is measured for a HUD that is gone.
        self.telemetry.set_visible(false).await;
        self.orchestrator.close_session().await;
        // Independent: the last writes need no model.
        let (server, (), (), (), ()) = tokio::join!(
            self.server.stop(),
            self.plugins.shutdown(),
            self.sessions.flush(),
            // After the history's writes, which it waits for itself.
            self.memory.flush(),
            self.orchestrator.flush_settings()
        );
        if let Err(err) = server {
            tracing::warn!(error = %err, "model server did not stop cleanly");
        }
        // Last: on Windows the installer takes over and ends Jarvis.
        self.updates.install_on_exit().await;
    }
}

/// The stores of `jarvis.db`, created or migrated now: the conversations,
/// read back after a restart (JAR-9), and the long-term memory, on its own
/// connection, kept at each close and recalled at each turn (JAR-10).
fn open_database(data: &DataDir) -> anyhow::Result<(Arc<SessionManager>, Arc<Memory>)> {
    let database_file = data.database_file();
    let history = HistoryStore::open(&database_file)
        .with_context(|| format!("history database: cannot open {}", database_file.display()))?;
    let memory_bank = MemoryBank::open(&database_file)
        .with_context(|| format!("memory database: cannot open {}", database_file.display()))?;
    Ok((
        Arc::new(SessionManager::new(Arc::new(history))),
        Arc::new(Memory::new(Arc::new(memory_bank))),
    ))
}

/// The permission gate, on `permissions.toml` or, before it exists, the
/// spec's defaults: confirmations for the sensitive actions, this system's
/// protected folders (JAR-8, ADR-0024).
fn permission_gate(data: &DataDir, bus: &EventBus) -> anyhow::Result<PermissionGate> {
    let file = data.permissions_file();
    let settings = load_permissions(&file)
        .with_context(|| format!("permissions: cannot read {}", file.display()))?
        .unwrap_or_else(|| PermissionSettings {
            revision: 0,
            validation: ValidationMode::default(),
            rules: Vec::new(),
            protected_folders: default_protected_folders(),
            forbidden_folders: Vec::new(),
        });
    PermissionGate::new(
        bus.clone(),
        Arc::new(SystemPaths),
        Arc::new(ConfigPermissions::new(&file)),
        &data.root().to_string_lossy(),
        settings,
    )
    .with_context(|| {
        format!(
            "permissions: {} cannot be used (a folder that cannot be resolved, or a rule \
             that is refused)",
            file.display()
        )
    })
}

/// The system's IANA time zone, for the date and time of the system prompt.
fn system_time_zone() -> anyhow::Result<String> {
    let zone = jiff::tz::TimeZone::try_system().context("system time zone: cannot read it")?;
    zone.iana_name()
        .map(str::to_owned)
        .context("system time zone: it has no IANA name")
}

/// The recorded theme without a plugin's colors: `theme.select` refuses them
/// until plugins' themes are applied, so a hand-written one is not shown
/// either.
fn shown_theme(config: &Config) -> jarvis_protocol::Theme {
    let mut theme = config.theme.clone();
    if let Some(plugin) = theme.plugin_id.take() {
        tracing::warn!(%plugin, "a plugin's theme is ignored: not applied yet");
    }
    theme
}
