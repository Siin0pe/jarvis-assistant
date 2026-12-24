//! The first-launch journey ([ADR-0072]): which step the
//! user is on, which moves are allowed, and what `config.toml` keeps of it,
//! one key, `onboarding`. The core decides, the HUD draws what
//! `onboarding.state` says (ADR-0005).
//!
//! The rules of the journey are in [`policy`], one function each.
//!
//! [ADR-0072]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0072-onboarding-journey.md

use std::sync::{Arc, OnceLock};

use jarvis_protocol::{
    Bytes, CatalogueModel, CatalogueTier, Command, CommandError, CommandOutcome, CpuProbe, Event,
    GpuProbe, MachineState, ModelProfileId, ModelsFolderPlace, ModelsFolderReport, ModelsLocation,
    OnboardingProgress, OnboardingState, OnboardingStep, RecognitionModel, SettingsStore,
};
use parking_lot::Mutex;

use crate::events::EventBus;
use crate::orchestrator::Orchestrator;
use crate::profiles::ProfileManager;

mod folder;
mod host;
pub mod policy;

pub use host::{JourneyHost, JourneySelection, LanguageGate, OnboardingHost};
use policy::Facts;

/// The journey's state in memory, and what the file says.
#[derive(Debug, Clone)]
struct Journey {
    /// What `config.toml` holds under `onboarding`.
    stored: Option<OnboardingProgress>,
    step: OnboardingStep,
    open: bool,
    relaunched: bool,
    /// What the core found of the machine; `None` until it read it.
    machine: Option<MachineState>,
    /// The models folder in use and its disk's free space; `None` until read.
    models_folder: Option<ModelsFolderPlace>,
}

/// The first-launch journey.
pub struct Onboarding {
    bus: EventBus,
    store: Arc<dyn SettingsStore>,
    /// The catalogue's tiers, from `models.lock` at assembly.
    tiers: Vec<CatalogueTier>,
    /// The language models the model step offers, from the catalogue;
    /// `fits` is judged from `machine` when the state is built.
    models: Vec<CatalogueModel>,
    host: OnceLock<Arc<dyn OnboardingHost>>,
    /// Where the models live, and the bytes listening and the voices
    /// download there, set once at assembly.
    location: OnceLock<(Arc<dyn ModelsLocation>, u64)>,
    journey: Mutex<Journey>,
    /// Whether the journey is open, as last published: [`closed`](Onboarding::closed)
    /// waits on it.
    open: tokio::sync::watch::Sender<bool>,
    /// One command at a time: a move is validated, written, then applied.
    turn: tokio::sync::Mutex<()>,
}

impl LanguageGate for Onboarding {
    fn language_model_wanted(&self) -> bool {
        Self::language_model_wanted(self)
    }

    fn downloads_allowed(&self) -> bool {
        Self::downloads_allowed(self)
    }
}

impl std::fmt::Debug for Onboarding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Onboarding")
            .field("journey", &*self.journey.lock())
            .finish_non_exhaustive()
    }
}

impl Onboarding {
    /// The journey as `config.toml` left it (`stored`, read at start), recording
    /// each step reached through `store`, proposing among the
    /// catalogue's `tiers` and offering its `models`.
    /// Publishes `onboarding.state` at once, so `status` and a HUD that
    /// connects read it.
    #[must_use]
    pub fn new(
        bus: EventBus,
        store: Arc<dyn SettingsStore>,
        stored: Option<OnboardingProgress>,
        tiers: Vec<CatalogueTier>,
        models: Vec<CatalogueModel>,
    ) -> Self {
        let policy::JourneyStart { step, open } = policy::initial(stored);
        let onboarding = Self {
            bus,
            store,
            tiers,
            models,
            host: OnceLock::new(),
            location: OnceLock::new(),
            journey: Mutex::new(Journey {
                stored,
                step,
                open,
                relaunched: false,
                machine: None,
                models_folder: None,
            }),
            open: tokio::sync::watch::channel(open).0,
            turn: tokio::sync::Mutex::new(()),
        };
        onboarding.publish();
        onboarding
    }

    /// Reads the card, the processor and the memory once, at start, logs
    /// what it read, and publishes the journey's state with what the
    /// machine step shows and the tier the catalogue proposes.
    /// A machine without NVML, or with no NVIDIA card, answers no
    /// card; a value the system did not give stays unknown.
    pub async fn detect_machine(&self, gpu: &dyn GpuProbe, cpu: &dyn CpuProbe) {
        let (card, hardware) = tokio::join!(gpu.card(), cpu.hardware());
        let machine = policy::machine(card, hardware, &self.tiers);
        let card = machine.card.as_ref();
        let processor = machine.processor.as_ref();
        tracing::info!(
            card = card.and_then(|card| card.name.as_deref()),
            vram_total_mib = card
                .and_then(|card| card.vram_total_mib)
                .map(jarvis_protocol::Mib::get),
            driver = card.and_then(|card| card.driver_version.as_deref()),
            processor = processor.and_then(|processor| processor.name.as_deref()),
            cores = processor.and_then(|processor| processor.cores),
            threads = processor.and_then(|processor| processor.threads),
            memory_total_mib = machine.memory_total_mib.map(jarvis_protocol::Mib::get),
            proposed_profile = machine
                .proposed_profile
                .as_ref()
                .map(ModelProfileId::as_str),
            "machine read"
        );
        self.journey.lock().machine = Some(machine);
        self.publish();
    }

    /// The recognition model a first launch preselects (ADR-0114): the one
    /// recommended for the processor, once the machine is read, when
    /// `config.toml` holds no step of the journey. `None` once the journey
    /// began or ended: the model in the settings is then the user's own.
    #[must_use]
    pub fn first_launch_recognition(&self) -> Option<RecognitionModel> {
        let journey = self.journey.lock();
        if journey.stored.is_some() {
            return None;
        }
        journey
            .machine
            .as_ref()
            .map(|machine| machine.recommended_recognition)
    }

    /// Applies what the machine read decides beyond the journey's state:
    /// the largest model file the user may bring (`profiles`), and on a
    /// first launch the recognition model recommended for the processor,
    /// put in the settings through `orchestrator` so it downloads with the
    /// journey's other models (ADR-0114).
    pub async fn apply_machine(&self, profiles: &ProfileManager, orchestrator: &Orchestrator) {
        let machine = self.journey.lock().machine.clone();
        profiles.limit_brought_model(machine.and_then(|machine| machine.brought_model_max_mib));
        if let Some(model) = self.first_launch_recognition()
            && let CommandOutcome::Rejected { error } =
                orchestrator.preselect_recognition(model).await
        {
            tracing::warn!(?error, "the recognition model was not preselected");
        }
    }

    /// Gives the journey the machine it judges steps by: set once, at
    /// assembly.
    pub fn set_host(&self, host: Arc<dyn OnboardingHost>) {
        if self.host.set(host).is_err() {
            tracing::warn!("the journey already has its host");
        }
    }

    /// Gives the journey where the models live, and the bytes listening and
    /// the voices download there: set once, at assembly.
    pub fn set_models_location(&self, location: Arc<dyn ModelsLocation>, speech_bytes: u64) {
        if self.location.set((location, speech_bytes)).is_err() {
            tracing::warn!("the journey already has its models location");
        }
    }

    /// Reads the models folder in use and the free space of its disk, on the
    /// blocking pool, then publishes the journey's state with them.
    pub async fn refresh_models_folder(&self) {
        let Some((location, _)) = self.location.get().cloned() else {
            return;
        };
        match tokio::task::spawn_blocking(move || location.status()).await {
            Ok(place) => {
                self.journey.lock().models_folder = Some(place);
                self.publish();
            }
            Err(error) => tracing::warn!(%error, "the models folder could not be read"),
        }
    }

    /// Returns once the journey is closed: at once when `config.toml`
    /// says it is done, else when `onboarding.finish` ends it. Jarvis wakes
    /// then. Cancel safe.
    pub async fn closed(&self) {
        let mut open = self.open.subscribe();
        // The sender lives as long as `self`, which this call borrows.
        if open.wait_for(|open| !*open).await.is_err() {
            tracing::debug!("the journey's state is gone");
        }
    }

    /// Where the journey stands now.
    #[must_use]
    pub fn state(&self) -> OnboardingState {
        self.state_of(self.journey.lock().clone())
    }

    /// Whether the language model and its projector are wanted now: the
    /// journey has reached the step that starts them, or is over
    /// ([`policy::language_model_wanted`]).
    #[must_use]
    pub fn language_model_wanted(&self) -> bool {
        policy::language_model_wanted(self.journey.lock().stored)
    }

    /// Whether the listening and voice models may download now: the folder
    /// step has been left, or the journey is over
    /// ([`policy::downloads_allowed`]).
    #[must_use]
    pub fn downloads_allowed(&self) -> bool {
        policy::downloads_allowed(self.journey.lock().stored)
    }

    /// Handles `onboarding.get`, `.go`, `.finish` and `.restart`; gives any
    /// other command back.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not the journey's.
    pub async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        let result: Result<CommandOutcome, CommandError> = match command {
            Command::OnboardingGet => Ok(CommandOutcome::Onboarding {
                onboarding: self.state(),
            }),
            Command::OnboardingGo { step } => self
                .go(step)
                .await
                .map(|onboarding| CommandOutcome::Onboarding { onboarding }),
            Command::OnboardingFinish => self
                .finish()
                .await
                .map(|onboarding| CommandOutcome::Onboarding { onboarding }),
            Command::OnboardingRestart => Ok(CommandOutcome::Onboarding {
                onboarding: self.restart().await,
            }),
            Command::OnboardingModelsFolder { folder } => self.choose_models_folder(folder).await,
            other => return Err(other),
        };
        Ok(match result {
            Ok(outcome) => outcome,
            Err(error) => CommandOutcome::Rejected { error },
        })
    }

    async fn go(&self, target: OnboardingStep) -> Result<OnboardingState, CommandError> {
        let _turn = self.turn.lock().await;
        let facts = self.facts();
        let now = self.journey.lock().clone();
        let refuse = |reason: &str| CommandError::OnboardingRefused {
            step: target,
            reason: reason.to_owned(),
        };
        if !now.open {
            return Err(refuse("the journey is not open"));
        }
        if target.index() > now.step.index() {
            if target.index() > now.step.index() + 1 {
                return Err(refuse("steps cannot be skipped: go to the next one"));
            }
            policy::may_leave(now.step, facts).map_err(refuse)?;
        }
        // The furthest step reached is the one written: going back does not
        // forget where the user got to. A relaunch writes nothing.
        let reached = (!now.relaunched && Self::is_further(now.stored, target))
            .then_some(OnboardingProgress::Step(target));
        if let Some(progress) = reached {
            self.record(progress, target).await?;
        }
        let downloads_before = policy::downloads_allowed(now.stored);
        let wanted_before = policy::language_model_wanted(now.stored);
        {
            let mut journey = self.journey.lock();
            journey.step = target;
            if reached.is_some() {
                journey.stored = reached;
            }
        }
        self.after_change(downloads_before, wanted_before);
        Ok(self.state())
    }

    async fn finish(&self) -> Result<OnboardingState, CommandError> {
        let _turn = self.turn.lock().await;
        let facts = self.facts();
        let now = self.journey.lock().clone();
        let refuse = |reason: &str| CommandError::OnboardingRefused {
            step: now.step,
            reason: reason.to_owned(),
        };
        if !now.open {
            return Err(refuse("the journey is not open"));
        }
        if now.relaunched {
            // Jarvis is already configured: nothing is written.
            let mut journey = self.journey.lock();
            journey.open = false;
            journey.relaunched = false;
            drop(journey);
            self.publish();
            return Ok(self.state());
        }
        policy::may_finish(now.step, facts).map_err(refuse)?;
        self.record(OnboardingProgress::Done, now.step).await?;
        let downloads_before = policy::downloads_allowed(now.stored);
        let wanted_before = policy::language_model_wanted(now.stored);
        {
            let mut journey = self.journey.lock();
            journey.stored = Some(OnboardingProgress::Done);
            journey.open = false;
        }
        self.after_change(downloads_before, wanted_before);
        Ok(self.state())
    }

    async fn restart(&self) -> OnboardingState {
        let _turn = self.turn.lock().await;
        {
            let mut journey = self.journey.lock();
            if journey.open {
                return self.state_of(journey.clone());
            }
            // Held in memory: the file still says `"done"`, so closing Jarvis
            // now does not take the user through it again.
            journey.open = true;
            journey.relaunched = true;
            journey.step = OnboardingStep::Folder;
        }
        self.publish();
        self.state()
    }

    /// Writes `progress` before the move is applied; a write that fails
    /// refuses the move and changes nothing.
    async fn record(
        &self,
        progress: OnboardingProgress,
        step: OnboardingStep,
    ) -> Result<(), CommandError> {
        let store = Arc::clone(&self.store);
        let written = tokio::task::spawn_blocking(move || store.save_onboarding(progress)).await;
        match written {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(Self::not_saved(step, &error.to_string())),
            Err(error) => Err(Self::not_saved(step, &error.to_string())),
        }
    }

    fn not_saved(step: OnboardingStep, error: &str) -> CommandError {
        tracing::error!(%error, "cannot record the first-launch journey");
        CommandError::OnboardingRefused {
            step,
            reason: "where the journey stands could not be saved".to_owned(),
        }
    }

    /// Publishes the state, and tells the host when the downloads have just
    /// become wanted.
    fn after_change(&self, downloads_before: bool, wanted_before: bool) {
        self.publish();
        let downloads_now = self.downloads_allowed();
        let wanted_now = self.language_model_wanted();
        let changed = (downloads_now && !downloads_before) || (wanted_now && !wanted_before);
        if changed && let Some(host) = self.host.get() {
            host.models_wanted();
        }
    }

    fn publish(&self) {
        let state = self.state();
        self.open.send_replace(state.open);
        self.bus.publish(None, Event::OnboardingState { state });
    }

    fn facts(&self) -> Facts {
        let host = self.host.get();
        Facts {
            profile_chosen: host.is_some_and(|host| host.profile_chosen()),
            models_ready: host.is_some_and(|host| host.models_ready()),
        }
    }

    /// Whether `target` is further than what `stored` says.
    fn is_further(stored: Option<OnboardingProgress>, target: OnboardingStep) -> bool {
        match stored {
            None => target.index() > OnboardingStep::Folder.index(),
            Some(OnboardingProgress::Step(step)) => target.index() > step.index(),
            Some(OnboardingProgress::Done) => false,
        }
    }

    /// The bytes the first launch downloads for the active or proposed
    /// profile, listening and the voices ([`policy::needed_bytes`]).
    fn needed_bytes(&self, journey: &Journey) -> Option<u64> {
        let host = self.host.get();
        let chosen = if host.is_some_and(|host| host.profile_chosen()) {
            host.and_then(|host| host.active_profile())
        } else {
            None
        };
        let profile = chosen.or_else(|| {
            journey
                .machine
                .as_ref()
                .and_then(|machine| machine.proposed_profile.clone())
        });
        let speech = self.location.get().map_or(0, |(_, speech)| *speech);
        policy::needed_bytes(&self.models, profile.as_ref(), speech)
    }

    fn state_of(&self, journey: Journey) -> OnboardingState {
        let models = self
            .models
            .iter()
            .cloned()
            .map(|mut model| {
                model.fits = policy::fits(&model, journey.machine.as_ref());
                model
            })
            .collect();
        let needed_bytes = self.needed_bytes(&journey).map(Bytes::new);
        let changeable =
            policy::folder_may_change(journey.open, journey.relaunched, journey.stored);
        let models_folder = journey.models_folder.map(|place| ModelsFolderReport {
            folder: place.folder,
            disk: place.disk,
            free_bytes: place.free_bytes.map(Bytes::new),
            needed_bytes,
            changeable,
        });
        OnboardingState {
            steps: OnboardingStep::ALL.to_vec(),
            step: journey.step,
            open: journey.open,
            relaunched: journey.relaunched,
            machine: journey.machine,
            models,
            profile_chosen: self.host.get().is_some_and(|host| host.profile_chosen()),
            models_folder,
        }
    }
}
