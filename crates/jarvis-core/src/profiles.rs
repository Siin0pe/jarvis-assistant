//! [`ProfileManager`]: which model profile runs, and switching to another
//! one without losing the session (EF-12). The design has
//! `Orchestrator → ProfileManager → ModelServer`: the manager implements the
//! orchestrator's [`Profiles`] port and drives the server through
//! [`ModelServer`]. It gets the profiles read at start and records each
//! switch through [`ProfileStore`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use jarvis_protocol::{
    CUSTOM_PROFILE, CatalogueModel, CommandError, Event, ModelError, ModelFiles, ModelHealth,
    ModelProfile, ModelProfileId, ModelServer, NoticeLevel, ProfileStore, SavedProfiles,
};
use parking_lot::Mutex;
use tokio::sync::watch;

use crate::events::{Delivery, EventBus};
use crate::models_move::{ModelsMoveGate, moving_error};
use crate::onboarding::policy;
use crate::orchestrator::{AddedProfile, Profiles};

mod context_size;
mod custom;
mod installed;
mod launch_settings;
mod move_gate;
mod sizing;
mod texts;

/// Why the profiles cannot be used at start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProfileError {
    /// `config.toml` has no profile: there is no model to run.
    #[error("config.toml has no model profile")]
    NoProfile,
    /// The saved active profile is no longer in `config.toml`. It is not
    /// replaced by another one in silence: the user chose it.
    #[error("the active profile {0} is not in config.toml")]
    UnknownActive(ModelProfileId),
}

/// The model profiles: the active one, the list, and the switch.
///
/// A switch runs in the background: `select` returns once it is accepted,
/// then `profile.changed` follows when the new model is ready, or a notice
/// when it fails and the previous model runs again. One switch at a time;
/// choosing the active profile starts its server again when it is `down`,
/// and does nothing otherwise. `custom` with another file brought since is a
/// switch like any other.
#[derive(Debug, Clone)]
pub struct ProfileManager {
    inner: Arc<Inner>,
}

struct Inner {
    server: Arc<dyn ModelServer>,
    store: Arc<dyn ProfileStore>,
    bus: EventBus,
    state: Mutex<State>,
    switching: AtomicBool,
    /// `switching` for those who wait on it ([`Profiles::switch_running`]).
    running: watch::Sender<bool>,
    /// The active profile was chosen by the user, or read from
    /// `config.toml`: its name is written there.
    chosen: AtomicBool,
    /// The launch settings changed and no restart followed: the switch in
    /// progress, once over, starts the server again if it read others.
    relaunch_owed: AtomicBool,
    /// Jarvis is not awake yet: until [`ProfileManager::start`], a choice
    /// is adopted and an installed model starts nothing.
    asleep: AtomicBool,
    /// Whether a profile's model files are not installed yet, set at
    /// assembly: such a profile is adopted, not started.
    awaiting_install: OnceLock<AwaitingInstall>,
    /// Reads the model file the user brings, set at assembly:
    /// without it, `profile.add` is refused.
    model_files: OnceLock<Arc<dyn ModelFiles>>,
    /// The model's name of each profile of the catalogue, set at assembly:
    /// a notice names a profile as the settings show it.
    catalogue_names: OnceLock<HashMap<ModelProfileId, String>>,
    /// Held by a models folder move, set at assembly (ADR-0243).
    move_gate: OnceLock<Arc<ModelsMoveGate>>,
    /// What sizes the context of the next launch (`context_size.rs`).
    context: Mutex<sizing::ContextSizing>,
    /// The last launch says its own failure (above 32k, or on a brought
    /// model): raised by it, lowered when it succeeds or the next one begins.
    says_failure: AtomicBool,
}

/// Tells whether the model of a profile is not installed yet.
pub type AwaitingInstall = Arc<dyn Fn(&ModelProfile) -> bool + Send + Sync>;

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inner")
            .field("switching", &self.switching)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
struct State {
    profiles: Vec<ModelProfile>,
    active: ModelProfile,
}

impl ProfileManager {
    /// A manager of `saved`, the profiles read at start with the rest of
    /// `config.toml`, recording each switch through `store`. The active one
    /// is the saved choice, or the first profile when none was made.
    ///
    /// # Errors
    ///
    /// [`ProfileError`] when there is no profile, or the saved choice names
    /// a profile that no longer exists.
    pub fn new(
        server: Arc<dyn ModelServer>,
        store: Arc<dyn ProfileStore>,
        saved: SavedProfiles,
        bus: EventBus,
    ) -> Result<Self, ProfileError> {
        let chosen = saved.active.is_some();
        let active = match &saved.active {
            Some(name) => saved
                .profiles
                .iter()
                .find(|profile| &profile.name == name)
                .ok_or_else(|| ProfileError::UnknownActive(name.clone()))?,
            None => saved.profiles.first().ok_or(ProfileError::NoProfile)?,
        }
        .clone();
        Ok(Self {
            inner: Arc::new(Inner {
                server,
                store,
                bus,
                state: Mutex::new(State {
                    profiles: saved.profiles,
                    active,
                }),
                switching: AtomicBool::new(false),
                running: watch::Sender::new(false),
                relaunch_owed: AtomicBool::new(false),
                chosen: AtomicBool::new(chosen),
                asleep: AtomicBool::new(false),
                awaiting_install: OnceLock::new(),
                model_files: OnceLock::new(),
                catalogue_names: OnceLock::new(),
                move_gate: OnceLock::new(),
                context: Mutex::default(),
                says_failure: AtomicBool::new(false),
            }),
        })
    }

    /// Starts the model server on the active profile: Jarvis wakes. From
    /// then on a choice and an installed model start the server.
    ///
    /// # Errors
    ///
    /// The [`ModelError`] of the server; its state is also published as
    /// `model.health`.
    pub async fn start(&self) -> Result<(), ModelError> {
        self.inner.asleep.store(false, Ordering::Release);
        let profile = self.inner.state.lock().active.clone();
        self.first_load(&profile).await
    }

    /// Keeps the model server stopped until [`start`](Self::start): the
    /// first-launch journey runs, and Jarvis is not awake. A
    /// `profile.select` meanwhile records the choice without a start, and a
    /// model the installer finishes waits for the start too, so nothing
    /// loads and no failure is told while the journey downloads the model.
    pub fn sleep(&self) {
        self.inner.asleep.store(true, Ordering::Release);
    }

    /// Whether the active profile is written in `config.toml`: read from
    /// it at start, or chosen since by `profile.select`. The first-launch
    /// journey does not leave its model step before.
    #[must_use]
    pub fn chosen(&self) -> bool {
        self.inner.chosen.load(Ordering::Acquire)
    }

    /// A first start seeds the catalogue with a profile active without
    /// writing it: that active profile is not a choice, so `profile.select`
    /// for it must record one.
    pub fn forget_choice(&self) {
        self.inner.chosen.store(false, Ordering::Release);
    }

    /// Gives the manager the reader of the model file the user brings
    /// (`profile.add`): the disk is the adapter's, never the core's.
    /// The first call's reader stays.
    pub fn model_files(&self, files: Arc<dyn ModelFiles>) {
        if self.inner.model_files.set(files).is_err() {
            tracing::warn!("the model file reader was given twice: the first one stays");
        }
    }

    /// Gives the manager the model's name of each profile of the catalogue
    /// (`jarvis_models::catalogue::models`), so a notice says « Qwen3.5-9B »,
    /// never the profile's id. Set once, at assembly.
    pub fn catalogue_names(&self, models: &[CatalogueModel]) {
        let names = models
            .iter()
            .map(|model| (model.profile.clone(), model.name.clone()))
            .collect();
        if self.inner.catalogue_names.set(names).is_err() {
            tracing::warn!("the catalogue's names were given twice: the first ones stay");
        }
    }

    /// Tells the manager how to know that a profile's model is not
    /// installed yet. Such a profile is adopted by `profile.select` without
    /// starting a server that has no file to load: the installer starts it
    /// when the model is ready
    /// ([`ModelReady`](crate::model_install::ModelReady)). Set once, at
    /// assembly.
    pub fn awaiting_install(&self, check: AwaitingInstall) {
        if self.inner.awaiting_install.set(check).is_err() {
            tracing::warn!("the profiles already know how to tell an install is awaited");
        }
    }

    /// Runs `work` as the one switch in progress; a second one is refused.
    /// A guard waits for it: it always ends the switch, and a panic still
    /// gets a notice instead of a silent stop.
    fn spawn_switch<F>(&self, work: F) -> Result<(), CommandError>
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        if self.inner.switching.swap(true, Ordering::AcqRel) {
            return Err(CommandError::InvalidArgument {
                reason: "a model switch is already running".to_owned(),
            });
        }
        self.inner.running.send_replace(true);
        let task = tokio::spawn(work);
        let manager = self.clone();
        tokio::spawn(async move {
            let ended = task.await;
            let inner = &manager.inner;
            // Before the flag drops, so it never overwrites the next switch's.
            inner.running.send_replace(false);
            // A swap, not a store: it sees what a refused caller wrote
            // before it was refused, `relaunch_owed` among it.
            inner.switching.swap(false, Ordering::AcqRel);
            if let Err(err) = ended {
                tracing::error!(error = %err, "the model switch task failed");
                inner.notify(NoticeLevel::Error, texts::broken(inner.bus.language()));
            }
            // A choice made while the switch ran was refused a restart.
            manager.relaunch_if_changed().await;
        });
        Ok(())
    }
}

#[async_trait]
impl Profiles for ProfileManager {
    fn switch_running(&self) -> watch::Receiver<bool> {
        self.inner.running.subscribe()
    }

    fn switching(&self) -> bool {
        self.inner.switching.load(Ordering::Acquire)
            || self.inner.says_failure.load(Ordering::Acquire)
    }

    fn active(&self) -> ModelProfile {
        self.inner.state.lock().active.clone()
    }

    fn all(&self) -> Vec<ModelProfile> {
        self.inner.state.lock().profiles.clone()
    }

    async fn add(&self, path: &str) -> Result<AddedProfile, CommandError> {
        // No reader, no check: the file is refused, never read by the core.
        let Some(files) = self.inner.model_files.get().map(Arc::clone) else {
            tracing::error!("no model file reader: profile.add is refused");
            return Err(CommandError::InvalidArgument {
                reason: "the model could not be checked".to_owned(),
            });
        };
        // A copy: the port lends the path to the blocking task.
        let checked = path.to_owned();
        let max_mib = policy::brought_model_max_mib(self.inner.context.lock().card);
        let added =
            tokio::task::spawn_blocking(move || custom::checked(files.as_ref(), &checked, max_mib))
                .await
                .map_err(|err| {
                    tracing::error!(error = %err, "the model check task failed");
                    CommandError::InvalidArgument {
                        reason: "the model could not be checked".to_owned(),
                    }
                })??;
        // Recorded before the answer, so a restart reads it back; a failed
        // record adds nothing.
        // The canonical path the check resolved, never the one typed.
        let store = Arc::clone(&self.inner.store);
        let written = added
            .profile
            .origin
            .brought_path()
            .unwrap_or_default()
            .to_owned();
        let recorded = tokio::task::spawn_blocking(move || store.save_custom_model(&written)).await;
        if !matches!(recorded, Ok(Ok(()))) {
            tracing::error!("cannot record the model the user brought");
            return Err(CommandError::InvalidArgument {
                reason: "the model could not be saved".to_owned(),
            });
        }
        let mut state = self.inner.state.lock();
        match state
            .profiles
            .iter_mut()
            .find(|known| known.name.as_str() == CUSTOM_PROFILE)
        {
            Some(existing) => *existing = added.profile.clone(),
            None => state.profiles.push(added.profile.clone()),
        }
        Ok(added)
    }

    async fn select(&self, profile: &ModelProfileId) -> Result<(), CommandError> {
        if self.inner.moving() {
            return Err(moving_error());
        }
        let (previous, next) = {
            let state = self.inner.state.lock();
            let next = state
                .profiles
                .iter()
                .find(|known| &known.name == profile)
                .ok_or_else(|| CommandError::UnknownProfile {
                    // A copy: the event owns the name.
                    profile: profile.clone(),
                })?
                .clone();
            (state.active.clone(), next)
        };
        if same_model(&next, &previous) {
            // The default profile, chosen without a change, is still written
            // once: the first-launch journey needs the choice recorded.
            if !self.chosen() {
                self.inner.adopt(next.clone()).await?;
            }
            // The active profile does nothing, unless its server gave up:
            // then choosing it starts the server again. Not while Jarvis
            // sleeps, nor before its model is installed: the start of Jarvis
            // and the installer start it.
            if self.inner.held(&next)
                || !matches!(self.inner.server.health().await, ModelHealth::Down { .. })
            {
                return Ok(());
            }
            let inner = Arc::clone(&self.inner);
            return self.spawn_switch(async move { inner.restart(next).await });
        }
        if self.inner.held(&next) {
            return self.inner.adopt(next).await;
        }
        let inner = Arc::clone(&self.inner);
        self.spawn_switch(async move { inner.switch(previous, next).await })
    }
}

impl Inner {
    /// Whether choosing `profile` starts no server: Jarvis sleeps, or
    /// its model is not installed yet.
    fn held(&self, profile: &ModelProfile) -> bool {
        self.asleep.load(Ordering::Acquire)
            || self
                .awaiting_install
                .get()
                .is_some_and(|awaiting| awaiting(profile))
    }

    /// Makes `profile` the active one and writes it, without starting a
    /// server: Jarvis sleeps, its model is not installed yet, or it already
    /// runs. Recorded
    /// before the answer, so a caller that goes on reads it written.
    async fn adopt(&self, profile: ModelProfile) -> Result<(), CommandError> {
        let store = Arc::clone(&self.store);
        let name = profile.name.clone();
        let written = tokio::task::spawn_blocking(move || store.save_active(&name)).await;
        if !matches!(written, Ok(Ok(()))) {
            tracing::error!(profile = %profile.name, "cannot record the active profile");
            return Err(CommandError::InvalidArgument {
                reason: format!("the choice of {} could not be saved", profile.name),
            });
        }
        self.chosen.store(true, Ordering::Release);
        let name = profile.name.clone();
        {
            let mut state = self.state.lock();
            // The one already active keeps the context it was launched with.
            if !same_model(&state.active, &profile) {
                state.active = profile;
            }
        }
        self.bus
            .publish(None, Event::ProfileChanged { profile: name });
        Ok(())
    }

    /// Starts the server again on the active profile after `down`:
    /// the way back when there is no other profile to choose. A start that
    /// fails says so with a notice.
    async fn restart(&self, profile: ModelProfile) {
        match self.launch(&profile).await {
            Ok(launched) => self.ran(launched),
            // Stopped meanwhile: nothing failed.
            Err(ModelError::Cancelled) => {}
            Err(err) => {
                tracing::warn!(profile = %profile.name, error = %err, "cannot restart the model server");
                self.notify(
                    NoticeLevel::Error,
                    texts::restart_failed(self.bus.language(), &self.named(&profile)),
                );
            }
        }
    }

    /// Restarts the server on `next`; on failure, back on `previous`.
    async fn switch(&self, previous: ModelProfile, next: ModelProfile) {
        match self.launch(&next).await {
            Ok(launched) => self.state.lock().active = launched,
            // Stopped meanwhile: the previous server must not start either.
            Err(ModelError::Cancelled) => return,
            Err(err) => {
                tracing::warn!(profile = %next.name, error = %err, "cannot start the profile");
                // The language is read once the previous model is back: its
                // load is long enough for the user to change it.
                let text = if self.held(&previous) {
                    // The previous profile is not installed yet (or Jarvis sleeps):
                    // do not try to launch it; report only the failed model.
                    texts::start_failed(self.bus.language(), &self.named(&next))
                } else {
                    match self.launch(&previous).await {
                        Ok(launched) => {
                            self.ran(launched);
                            texts::stayed(
                                self.bus.language(),
                                &self.named(&next),
                                &self.named(&previous),
                            )
                        }
                        Err(err) => {
                            tracing::error!(profile = %previous.name, error = %err, "cannot restart the previous profile");
                            texts::neither(
                                self.bus.language(),
                                &self.named(&next),
                                &self.named(&previous),
                            )
                        }
                    }
                };
                self.notify(NoticeLevel::Error, text);
                return;
            }
        }
        // The model runs on the new profile whatever happens to the file:
        // a failed record is reported, the switch stands.
        let store = Arc::clone(&self.store);
        let name = next.name.clone();
        let recorded = tokio::task::spawn_blocking(move || store.save_active(&name)).await;
        let failure = match recorded {
            Ok(Ok(())) => None,
            Ok(Err(err)) => Some(err.to_string()),
            Err(err) => Some(err.to_string()),
        };
        if failure.is_none() {
            self.chosen.store(true, Ordering::Release);
        }
        if let Some(err) = failure {
            tracing::error!(profile = %next.name, error = %err, "cannot record the active profile");
            self.notify(
                NoticeLevel::Warning,
                texts::not_recorded(self.bus.language(), &self.named(&next)),
            );
        }
        self.bus
            .publish(None, Event::ProfileChanged { profile: next.name });
    }

    /// The name of `profile` a notice says: its model's for a profile of the
    /// catalogue.
    fn named(&self, profile: &ModelProfile) -> texts::ShownName {
        static NONE: std::sync::LazyLock<HashMap<ModelProfileId, String>> =
            std::sync::LazyLock::new(HashMap::new);
        let catalogue = self.catalogue_names.get().unwrap_or(&NONE);
        texts::shown(profile, catalogue)
    }

    /// Publishes a notice of Jarvis itself, said aloud: a switch may have
    /// been asked by voice, with the HUD hidden.
    fn notify(&self, level: NoticeLevel, text: String) {
        self.bus.notify(level, text, Delivery::Spoken);
    }
}

/// Whether `a` and `b` run the same model files: `custom` keeps its name
/// when the user brings another file.
fn same_model(a: &ModelProfile, b: &ModelProfile) -> bool {
    a.name == b.name && a.origin == b.origin
}

#[cfg(test)]
mod tests;
