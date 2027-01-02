//! The composition root (ADR-0235): the shell reads the
//! configuration and the storage, builds the model server, and plugs the
//! adapters into the core's ports to make one [`Jarvis`].
//!
//! Required for a text turn, so the start fails and names it when it is
//! missing: the data folder, `config.toml`, `jarvis.db`, the llama-server
//! program, a model profile with its files, and the system time zone.
//! Installed in the background: the models of `models.lock` the
//! application needs ([`ModelInstaller`]), whose progress shows as
//! `models.state`, and the updates of Jarvis ([`UpdateManager`]),
//! shown as `update.state`. Optional: the voice ([`VoiceServiceClient`]),
//! started in the background, whose failure shows as `voice.health` and leaves typed
//! requests working; the build's plugins ([`PluginHost`]), a
//! broken one refused with a notice; and, off until a feature needs them,
//! the secrets. None of them is replaced by a fake: each stand-in says what
//! is missing.

use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, bail};
use jarvis_core::{
    ConnectionHost, EventBus, HomeReader, HomeWatch, JourneyHost, LanguageGate, ModelInstaller,
    ModelsFolderService, Onboarding, Orchestrator, OrchestratorConfig, OrchestratorPorts,
    PermissionGate, PluginHost, ProfileManager, Profiles, RecognitionChoice, ServerSearch,
    SessionManager, StatusBoard, Telemetry, ToolRegistry, UpdateManager,
};
use jarvis_model::{Launcher, LlamaServerConfig, LlamaServerManager, LocalEmbedder, SystemGpu};
use jarvis_protocol::{
    Catalogues, CoreSettings, CoreStatus, CpuProbe, Engine, GpuProbe, LaunchSettings, ModelServer,
    ModelStore, ModelsLocation, PluginStore, ProfileStore, ServerHost, SettingsStore, Updater,
    VoiceLink,
};
use jarvis_storage::{Config, ConfigStore, DataDir};
use jarvis_voice::{VoiceParts, VoiceServiceClient};

use crate::builtin_plugins::PluginSources;
use crate::clock::SystemClock;
use crate::connection_consent::NativeConsent;
use crate::cpu::SystemCpu;
use crate::i18n;
use crate::plugin_windows::PluginWindows;
use config::{config_store, shown_theme, system_time_zone};
use connections::connection_host;
use database::open_database;
use engine::agent_loop;
use permissions::permission_gate;
use plugins::{HostPorts, plugin_host};
use updates::update_manager;

pub(crate) use sidecar::exe_dir;
pub use sidecar::{LLAMA_SERVER_ENV, llama_server_program};

mod commands;
mod config;
mod connections;
mod database;
mod engine;
mod folders;
mod journey;
mod listening;
mod models_location;
mod permissions;
mod plugins;
mod sidecar;
mod stop;
mod telemetry;
mod tool_search;
mod updates;

/// Jarvis assembled: the orchestrator that runs the turns, the bus of its
/// events, and the model server it talks to.
pub struct Jarvis {
    orchestrator: Arc<Orchestrator>,
    /// The settings of `config.toml`, as read at start.
    settings: CoreSettings,
    /// Whether `config.toml` said, at start, that the user answered about
    /// the start with the computer.
    autostart_asked: bool,
    /// Every record in `config.toml`.
    store: Arc<ConfigStore>,
    /// The shell's Fluent catalogues (ADR-0248).
    catalogues: Arc<Catalogues>,
    bus: EventBus,
    profiles: Arc<ProfileManager>,
    server: Arc<LlamaServerManager>,
    /// Finds the tools close to a request, on a server of its own.
    tool_search: Option<Arc<LocalEmbedder>>,
    permissions: PermissionGate,
    /// The conversations, recorded in `jarvis.db`.
    sessions: Arc<SessionManager>,
    voice: Arc<VoiceServiceClient>,
    /// Answers `status`.
    status: StatusBoard,
    /// The telemetry and sound levels of a visible HUD (`hud.visibility`).
    telemetry: Telemetry,
    /// The models' installation (`models.download`, `models.pause`).
    models: Arc<ModelInstaller>,
    /// The models folder (`modelsFolder.check`, `.move`, `.cancel`).
    models_folder: Arc<ModelsFolderService>,
    /// The first-launch journey (`onboarding.*`).
    onboarding: Arc<Onboarding>,
    /// The graphics card's probe, also read once by the journey's machine
    /// step.
    gpu: Arc<dyn GpuProbe>,
    /// The processor's probe, also read once by the journey's machine step.
    cpu: Arc<dyn CpuProbe>,
    /// What links the journey to the profiles and the installer.
    journey_host: Arc<JourneyHost>,
    /// The recognition model chosen, which the installer follows.
    recognition: Arc<RecognitionChoice>,
    /// The updates of Jarvis (`update.check`, `update.install`).
    updates: UpdateManager,
    /// The build's plugins (`plugin.list`, `enable`, `disable`).
    plugins: PluginHost,
    /// The folders of the plugins' window pages, served to the HUD.
    windows: PluginWindows,
    /// The connections to MCP servers online (`connection.*`).
    connections: ConnectionHost,
    /// Reads the permitted connected sources that declare a line in the background.
    home: HomeWatch,
    /// The search for a service's server (`connection.search`).
    search: Arc<ServerSearch>,
    /// The native dialog that confirms a local MCP program (`connection.add_local`).
    local_consent: Arc<NativeConsent>,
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
    /// `voice` ([`SystemVoice`](jarvis_voice::SystemVoice) on the models
    /// folder); the models it needs are installed through
    /// `models` ([`ModelsFolder`](jarvis_models::ModelsFolder) on the same
    /// folder), the plugins read from `plugins`, and the updates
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
        let previous_models_folder = config.previous_models_folder.clone();
        let recorded = connections::recorded(&config)?;
        let (mut settings, saved_profiles) = config.into_parts();
        // A choice written in the file; a first start seeds the catalogue
        // without writing one, so the journey still records the user's.
        let profile_chosen = saved_profiles.active.is_some();
        let chosen_profile = saved_profiles.active.clone();
        let builtin_catalogue = saved_profiles.profiles.is_empty();
        // A first start has no profile: the catalogue, one per card size,
        // and the GGUF file the user brought beside it.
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
                Arc::clone(&launcher),
            )
            .context("model server")?,
        );
        let tool_search = engine::tool_search(&manifest, program, &models_dir, launcher)?;
        // One store for every record in `config.toml`: they are made one at
        // a time.
        let store = Arc::new(config_store(&config_file));
        config::preselect_language(
            &mut settings,
            &config_file,
            crate::start_failure::system_locale(),
            &*store,
        );
        // `status` reads the recorded theme before any `theme.select`, and
        // notices written before any `settings.changed` use the recorded language.
        let bus = EventBus::with_theme_and_language(theme, settings.language);
        let catalogues =
            Arc::new(i18n::catalogues().context("texts: the shell's catalogues cannot be read")?);
        let exe_dir = exe_dir()?;
        let installation = permissions::installation_folders(&exe_dir, plugins);
        let mut forbidden = vec![data.root().to_path_buf()];
        forbidden.extend(installation.clone());
        let registry = Arc::new(ToolRegistry::new(Arc::clone(&plugins.launcher)));
        let known = Arc::new(jarvis_plugins::known_services());
        let permissions = permission_gate(
            data,
            &installation,
            &bus,
            &registry,
            catalogues.as_ref(),
            settings.language,
            Arc::clone(&known),
        )?;
        let profiles = ProfileManager::new(
            Arc::clone(&server) as Arc<dyn ModelServer>,
            Arc::clone(&store) as Arc<dyn ProfileStore>,
            saved_profiles,
            bus.clone(),
        )
        .with_context(|| format!("model profile: {}", config_file.display()))?;
        // « Contexte » sizes the built-in catalogue only: the `ctxSize` of
        // a profile of `config.toml` is the user's.
        if builtin_catalogue {
            profiles.size_context_of(&jarvis_models::catalogue::models(
                &manifest,
                chosen_profile.as_ref(),
            ));
        }
        // The model file the user brings is read by the models' adapter,
        // never by the core.
        profiles.model_files(Arc::new(jarvis_models::DiskModelFiles));
        // A first start seeds the catalogue: its active profile is not a
        // choice, and the journey's `profile.select` records one.
        if !profile_chosen {
            profiles.forget_choice();
        }
        let profiles = Arc::new(profiles);
        // The profile's files, checked now rather than when the model starts
        // in the background. The key is drawn at each launch: none here.
        journey::check_active_profile(&profiles, program, &models_dir)?;
        let (engine, links, judge) = agent_loop(
            &server,
            tool_search.as_ref(),
            &registry,
            &permissions,
            &memory,
        )?;
        let engine = Arc::new(engine);
        // The agent loop also takes the connections' servers in.
        let servers = Arc::clone(&engine) as Arc<dyn ServerHost>;
        let engine: Arc<dyn Engine> = engine;
        let voice = Arc::new(VoiceServiceClient::new(voice));
        let orchestrator = Arc::new(Orchestrator::new(
            OrchestratorPorts {
                engine: Arc::clone(&engine),
                judge,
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
                folders: Arc::new(folders::user_folders()),
            },
        ));
        orchestrator.answer_settings_tools(&links.settings);
        orchestrator.answer_memory_tool(&links.memory);
        profiles.restart_between_answers(Arc::<Orchestrator>::downgrade(&orchestrator));
        let local_consent = Arc::new(NativeConsent::new(
            {
                let orchestrator = Arc::clone(&orchestrator);
                Arc::new(move || orchestrator.settings().language)
            },
            Arc::clone(&catalogues),
        ));
        let (connections, search) = connection_host(
            servers,
            &store,
            &bus,
            permissions.clone(),
            recorded,
            Arc::clone(&local_consent) as Arc<dyn jarvis_protocol::ConnectionConsent>,
            known,
        );
        connections.answer_tool(&links.connections);
        ServerSearch::answer_tool(&search, &links.connections);
        let (plugins, windows) = plugin_host(HostPorts {
            sources: plugins,
            choices: &plugin_choices,
            engine,
            registry: Arc::clone(&registry),
            bus: &bus,
            store: Arc::clone(&store) as Arc<dyn PluginStore>,
            orchestrator: &orchestrator,
            catalogues: catalogues.as_ref(),
            language: settings.language,
            connections: &connections,
        });
        orchestrator.answer_plugins(&plugins, &links.plugins);
        let home = HomeWatch::new(
            plugins.home(),
            registry as Arc<dyn HomeReader>,
            Arc::new(permissions.clone()),
            bus.clone(),
            Arc::new(SystemClock),
            {
                let orchestrator = Arc::clone(&orchestrator);
                Arc::new(move || orchestrator.settings().display.hidden_home_lines)
            },
        );
        let version = updater.current_version();
        let status = StatusBoard::new(
            bus.clone(),
            Arc::clone(&orchestrator),
            Arc::new(permissions.clone()),
            version,
        );
        let gpu: Arc<dyn GpuProbe> = Arc::new(SystemGpu::new(Arc::clone(&server)));
        let cpu: Arc<dyn CpuProbe> = Arc::new(SystemCpu::default());
        let telemetry = telemetry::of(&bus, &orchestrator, &voice, &gpu, &cpu);
        let recognition = Arc::new(RecognitionChoice::new(settings.recognition_model));
        let journey = journey::Journey::assemble(journey::JourneyParts {
            bus: &bus,
            store: &store,
            stored: onboarding_progress,
            profiles: &profiles,
            models,
            program,
            models_dir: &models_dir,
            manifest: &manifest,
            recognition: Arc::clone(&recognition),
            voice: &voice,
        });
        // The first-launch screen reads the models folder and checks a new
        // one before any download (ADR-0243).
        journey
            .onboarding
            .set_models_location(Arc::new(models_location::ShellModelsLocation::new(
                Arc::clone(&store),
                manifest,
                jarvis_models::DefaultFolder::new(data.default_models_dir()),
                jarvis_models::CurrentFolder::new(models_dir.clone()),
                forbidden.clone(),
            )) as Arc<dyn ModelsLocation>);
        // During the first-launch journey Jarvis is not awake: no
        // conversation, no model; `start` wakes him once it is over.
        if journey.onboarding.state().open {
            orchestrator.sleep();
            profiles.sleep();
        }
        let models_folder = folders::models_folder(
            data,
            models_dir,
            forbidden,
            &bus,
            &store,
            &journey.installer,
            previous_models_folder,
            &profiles,
            &orchestrator,
        );
        Ok(Self {
            updates: update_manager(data, &bus, updater, &orchestrator, &sessions),
            orchestrator,
            settings,
            autostart_asked,
            store,
            catalogues,
            bus,
            profiles,
            server,
            tool_search,
            permissions,
            sessions,
            voice,
            status,
            telemetry,
            models: journey.installer,
            models_folder,
            onboarding: journey.onboarding,
            gpu,
            cpu,
            journey_host: journey.host,
            recognition,
            plugins,
            windows,
            connections,
            home,
            search,
            local_consent,
        })
    }

    /// The folders of the plugins' window pages, which the
    /// `jarvis-plugin` scheme serves.
    pub(crate) fn plugin_windows(&self) -> &PluginWindows {
        &self.windows
    }

    /// The native local-program dialog, bound to the application once Tauri
    /// is built.
    pub(crate) fn local_consent(&self) -> &NativeConsent {
        &self.local_consent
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

    /// The shell's Fluent catalogues.
    pub(crate) fn catalogues(&self) -> Arc<Catalogues> {
        Arc::clone(&self.catalogues)
    }

    /// Where a change of the settings is recorded: `config.toml`, one key
    /// at a time.
    #[must_use]
    pub fn settings_store(&self) -> Arc<dyn SettingsStore> {
        Arc::clone(&self.store) as Arc<dyn SettingsStore>
    }

    /// The permission gate: `permission.decide`, `permission.settings` and
    /// `permission.update` go to it.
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

    /// The core's state now, as `status` answers it.
    #[must_use]
    pub fn status(&self) -> CoreStatus {
        self.status.status()
    }

    /// The event bus: the HUD subscribes to it.
    #[must_use]
    pub fn bus(&self) -> &EventBus {
        &self.bus
    }

    /// Starts the enabled plugins and the models' installation in the
    /// background (`plugin.state`, `models.state`),
    /// relays the model's health and the voice's events to the
    /// orchestrator, then starts the voice and the model on the active
    /// profile; returns once both are ready, or failed. The states go to
    /// the bus meanwhile: `model.health` (`starting`, `ready`, `down`), a
    /// typed request being refused until the model is ready, and one
    /// `voice.health`. A voice that fails leaves Jarvis usable from the
    /// keyboard. Runs inside the async runtime.
    ///
    /// While the first-launch journey is open, Jarvis sleeps: the voice
    /// opens once its models are installed, for the journey's voice test
    /// and its microphone step, and the model starts and Jarvis listens
    /// only when the journey ends.
    ///
    /// # Errors
    ///
    /// When the model server does not start; its state is `down` then.
    pub async fn start(&self) -> anyhow::Result<()> {
        // Before the machine is read, which can take seconds.
        self.profiles
            .follow_launch_settings(&self.bus, LaunchSettings::from(&self.settings));
        // The card, the processor and the memory, once: the journey's
        // machine step and the tier it proposes.
        self.onboarding
            .detect_machine(self.gpu.as_ref(), self.cpu.as_ref())
            .await;
        // The card's memory, for context sizing and the brought-model
        // warning, and on a first launch the recognition model the processor
        // gets (ADR-0243).
        self.onboarding
            .apply_machine(&self.profiles, &self.orchestrator)
            .await;
        // The models folder the first-launch screen shows, and the space its
        // disk has for the proposed profile's downloads (ADR-0243).
        self.onboarding.refresh_models_folder().await;
        // The relays run as long as the server and the voice publish.
        drop(self.orchestrator.relay_model_health(self.server.as_ref()));
        drop(self.orchestrator.listen());
        // Before the voice opens the microphone: push to talk is recorded.
        self.orchestrator.follow_microphone().await;
        // Returns at once: each plugin starts on its own task.
        self.plugins.start();
        // Subscribes ahead of the connections so no `Connected` event is missed.
        self.home.start();
        // Returns at once too: each connection connects on its own task.
        self.connections.start();
        // Returns at once: the folder a move left is cleaned on its own task.
        drop(self.models_folder.start());
        self.models.start().await;
        // Returns at once; not installed yet, a later request starts it.
        if let Some(tool_search) = &self.tool_search {
            tool_search::follow(Arc::clone(tool_search), &self.bus, &self.orchestrator);
        }
        // The installer follows the profile once the journey lets the
        // language model download.
        self.journey_host.follow_profile(
            &self.bus,
            Arc::clone(&self.onboarding) as Arc<dyn LanguageGate>,
        );
        // And the recognition model chosen in the settings (ADR-0244).
        Arc::clone(&self.recognition).follow(&self.bus, Arc::clone(&self.models));
        self.profiles
            .follow_context_size(&self.bus, self.settings.context_size);
        // Checks now and every 6 hours, on its own task.
        self.updates.start().await;
        let voice = async {
            tokio::select! {
                () = self.models.voice_installed() => {}
                () = self.onboarding.closed() => {}
            }
            self.voice.start(&self.settings).await
        };
        let model = async {
            self.onboarding.closed().await;
            self.orchestrator.awaken();
            self.profiles.start().await
        };
        let (_voice, model) = tokio::join!(voice, model);
        model.context("model server")
    }
}
