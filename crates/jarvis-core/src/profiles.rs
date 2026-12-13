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
    CUSTOM_PROFILE, CatalogueModel, CommandError, Event, Lang, ModelError, ModelFiles, ModelHealth,
    ModelPart, ModelProfile, ModelProfileId, ModelServer, NoticeLevel, ProfileStore, SavedProfiles,
};
use parking_lot::Mutex;

use crate::events::{Delivery, EventBus};
use crate::model_install::ModelReady;
use crate::orchestrator::Profiles;

mod custom;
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
/// and does nothing otherwise.
#[derive(Debug, Clone)]
pub struct ProfileManager {
    inner: Arc<Inner>,
}

struct Inner {
    server: Arc<dyn ModelServer>,
    store: Arc<dyn ProfileStore>,
    bus: EventBus,
    /// Language of the notices: the answers' language (EF-03).
    language: Lang,
    state: Mutex<State>,
    switching: AtomicBool,
    /// The active profile was chosen by the user, or read from
    /// `config.toml`: its name is written there.
    chosen: AtomicBool,
    /// Whether a profile's model files are not installed yet, set at
    /// assembly: such a profile is adopted, not started.
    awaiting_install: OnceLock<AwaitingInstall>,
    /// Reads the model file the user brings, set at assembly:
    /// without it, `profile.add` is refused.
    model_files: OnceLock<Arc<dyn ModelFiles>>,
    /// The model's name of each profile of the catalogue, set at assembly:
    /// a notice names a profile as the settings show it (ADR-0082).
    catalogue_names: OnceLock<HashMap<ModelProfileId, String>>,
}

/// Tells whether the model of a profile is not installed yet.
pub type AwaitingInstall = Arc<dyn Fn(&ModelProfile) -> bool + Send + Sync>;

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inner")
            .field("language", &self.language)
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
        language: Lang,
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
                language,
                state: Mutex::new(State {
                    profiles: saved.profiles,
                    active,
                }),
                switching: AtomicBool::new(false),
                chosen: AtomicBool::new(chosen),
                awaiting_install: OnceLock::new(),
                model_files: OnceLock::new(),
                catalogue_names: OnceLock::new(),
            }),
        })
    }

    /// Starts the model server on the active profile (start of Jarvis).
    ///
    /// # Errors
    ///
    /// The [`ModelError`] of the server; its state is also published as
    /// `model.health`.
    pub async fn start(&self) -> Result<(), ModelError> {
        let profile = self.inner.state.lock().active.clone();
        self.inner.server.start(&profile).await
    }

    /// Whether the active profile is written in `config.toml`: read from
    /// it at start, or chosen since by `profile.select`. The first-launch
    /// journey does not leave its model step before (ADR-0072).
    #[must_use]
    pub fn chosen(&self) -> bool {
        self.inner.chosen.load(Ordering::Acquire)
    }

    /// A first start seeds the catalogue with a profile active without
    /// writing it: that active profile is not a choice, so `profile.select`
    /// for it must record one (ADR-0072 point 2).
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
    /// (`jarvis_models::catalogue::models`), so a notice says « Qwen3.5-9B »
    /// where it said « Léger (8gb) » (ADR-0082). Set once, at assembly.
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
    /// when the model is ready ([`ModelReady`]). Set once, at assembly.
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
        let task = tokio::spawn(work);
        let inner = Arc::clone(&self.inner);
        tokio::spawn(async move {
            let ended = task.await;
            inner.switching.store(false, Ordering::Release);
            if let Err(err) = ended {
                tracing::error!(error = %err, "the model switch task failed");
                inner.notify(NoticeLevel::Error, texts::broken(inner.language));
            }
        });
        Ok(())
    }
}

/// The active profile starts its server again when the language model it
/// names has just been installed (ADR-0071): the server could not
/// start before (its file was not there), or runs on the file that the
/// install replaced.
impl ModelReady for ProfileManager {
    fn ready(&self, model_id: &str, _part: ModelPart, ready: &[String]) {
        let profile = self.inner.state.lock().active.clone();
        let named = [profile.model_id.as_deref(), profile.mmproj_id.as_deref()];
        if !named.contains(&Some(model_id)) {
            return;
        }
        // A model and its projector installed apart: the start waits for
        // the second, which it would fail on.
        if !named
            .into_iter()
            .flatten()
            .all(|id| ready.iter().any(|known| known == id))
        {
            return;
        }
        let inner = Arc::clone(&self.inner);
        let restarting = profile.clone();
        if self
            .spawn_switch(async move { inner.restart(restarting).await })
            .is_err()
        {
            // A switch is under way: it starts a server itself.
            tracing::debug!(profile = %profile.name, model = model_id, "no restart: a switch is running");
        }
    }
}

#[async_trait]
impl Profiles for ProfileManager {
    fn switching(&self) -> bool {
        self.inner.switching.load(Ordering::Acquire)
    }

    fn active(&self) -> ModelProfile {
        self.inner.state.lock().active.clone()
    }

    fn all(&self) -> Vec<ModelProfile> {
        self.inner.state.lock().profiles.clone()
    }

    async fn add(&self, path: &str) -> Result<ModelProfile, CommandError> {
        // No reader, no check: the file is refused, never read by the core.
        let Some(files) = self.inner.model_files.get().map(Arc::clone) else {
            tracing::error!("no model file reader: profile.add is refused");
            return Err(CommandError::InvalidArgument {
                reason: "the model could not be checked".to_owned(),
            });
        };
        let checked = path.to_owned();
        let profile =
            tokio::task::spawn_blocking(move || custom::checked(files.as_ref(), &checked))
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
        let written = profile.model_path.clone().unwrap_or_default();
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
            Some(existing) => *existing = profile.clone(),
            None => state.profiles.push(profile.clone()),
        }
        Ok(profile)
    }

    async fn select(&self, profile: &ModelProfileId) -> Result<(), CommandError> {
        let (previous, next) = {
            let state = self.inner.state.lock();
            let next = state
                .profiles
                .iter()
                .find(|known| &known.name == profile)
                .ok_or_else(|| CommandError::UnknownProfile {
                    profile: profile.clone(),
                })?
                .clone();
            (state.active.clone(), next)
        };
        if next.name == previous.name {
            // The default profile, chosen without a change, is still written
            // once: the first-launch journey needs the choice recorded.
            if !self.chosen() {
                self.inner.adopt(next.clone()).await?;
            }
            // The active profile does nothing, unless its server gave up:
            // then choosing it starts the server again.
            if !matches!(self.inner.server.health().await, ModelHealth::Down { .. }) {
                return Ok(());
            }
            let inner = Arc::clone(&self.inner);
            return self.spawn_switch(async move { inner.restart(next).await });
        }
        if self.inner.awaits_install(&next) {
            return self.inner.adopt(next).await;
        }
        let inner = Arc::clone(&self.inner);
        self.spawn_switch(async move { inner.switch(previous, next).await })
    }
}

impl Inner {
    /// Whether `profile`'s model is not installed yet.
    fn awaits_install(&self, profile: &ModelProfile) -> bool {
        self.awaiting_install
            .get()
            .is_some_and(|awaiting| awaiting(profile))
    }

    /// Makes `profile` the active one and writes it, without starting a
    /// server: its model is not installed yet, or it already runs. Recorded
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
        self.state.lock().active = profile;
        self.bus
            .publish(None, Event::ProfileChanged { profile: name });
        Ok(())
    }

    /// Starts the server again on the active profile after `down`:
    /// the way back when there is no other profile to choose. A start that
    /// fails says so with a notice.
    async fn restart(&self, profile: ModelProfile) {
        if let Err(err) = self.server.start(&profile).await {
            tracing::warn!(profile = %profile.name, error = %err, "cannot restart the model server");
            self.notify(
                NoticeLevel::Error,
                texts::restart_failed(self.language, &self.named(&profile)),
            );
        }
    }

    /// Restarts the server on `next`; on failure, back on `previous`.
    async fn switch(&self, previous: ModelProfile, next: ModelProfile) {
        if let Err(err) = self.server.start(&next).await {
            tracing::warn!(profile = %next.name, error = %err, "cannot start the profile");
            let text = match self.server.start(&previous).await {
                Ok(()) => texts::stayed(self.language, &self.named(&next), &self.named(&previous)),
                Err(err) => {
                    tracing::error!(profile = %previous.name, error = %err, "cannot restart the previous profile");
                    texts::neither(self.language, &self.named(&next), &self.named(&previous))
                }
            };
            self.notify(NoticeLevel::Error, text);
            return;
        }
        self.state.lock().active = next.clone();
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
                texts::not_recorded(self.language, &self.named(&next)),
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
        texts::shown(self.language, profile, catalogue)
    }

    /// Publishes a notice of Jarvis itself, said aloud: a switch may have
    /// been asked by voice, with the HUD hidden.
    fn notify(&self, level: NoticeLevel, text: String) {
        self.bus.notify(level, text, Delivery::Spoken);
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::ProfileKind;

    use super::*;

    fn profile(name: &str, kind: ProfileKind) -> ModelProfile {
        ModelProfile {
            name: ModelProfileId::new(name),
            kind,
            base_url: "http://127.0.0.1:8080".into(),
            model: format!("{name}.gguf"),
            mmproj: None,
            model_id: None,
            mmproj_id: None,
            model_path: None,
            ctx_size: 32_768,
            local: true,
        }
    }

    #[test]
    fn each_notice_is_written_in_the_answers_language() {
        let none = HashMap::new();
        for (lang, stayed, neither, not_recorded, broken) in [
            (
                Lang::Fr,
                "Le modèle « Léger » n'a pas pu démarrer, je reste sur le modèle « Standard ».",
                "Le modèle « Léger » n'a pas pu démarrer, et le modèle « Standard » non plus.",
                "Je suis passé au modèle « Léger », mais je reprendrai l'ancien au prochain démarrage.",
                "Le changement de modèle a échoué.",
            ),
            (
                Lang::En,
                "The model “Light” could not start, I am staying on “Standard”.",
                "Neither the model “Light” nor “Standard” could start.",
                "I switched to the model “Light”, but I will be back on the old one at the next start.",
                "The model switch failed.",
            ),
        ] {
            let light = texts::shown(lang, &profile("light", ProfileKind::Light), &none);
            let standard = texts::shown(lang, &profile("standard", ProfileKind::Standard), &none);
            assert_eq!(texts::stayed(lang, &light, &standard), stayed, "{lang:?}");
            assert_eq!(texts::neither(lang, &light, &standard), neither, "{lang:?}");
            assert_eq!(texts::not_recorded(lang, &light), not_recorded);
            assert_eq!(texts::broken(lang), broken, "{lang:?}");
        }
    }

    #[test]
    fn a_profile_is_named_as_the_settings_screen_names_it() {
        let none = HashMap::new();
        let fast = profile("rapide", ProfileKind::Light);
        assert_eq!(
            texts::shown(Lang::Fr, &fast, &none).to_string(),
            "Léger (rapide)"
        );
        let brought = ModelProfile {
            model: "Mistral-7B.Q4.gguf".to_owned(),
            model_path: Some("/home/me/Mistral-7B.Q4.gguf".to_owned()),
            ..profile("custom-1", ProfileKind::Standard)
        };
        let shown = texts::shown(Lang::Fr, &brought, &none);
        assert_eq!(shown.to_string(), "Mistral-7B.Q4");
        assert_eq!(
            texts::restart_failed(Lang::Fr, &shown),
            "Le modèle « Mistral-7B.Q4 » n'a pas pu redémarrer."
        );
    }

    #[test]
    fn a_profile_of_the_catalogue_is_named_by_its_model_never_its_id() {
        // « Léger (8gb) » and « Standard (16gb-qwen4) » were said before
        // (ADR-0082).
        let catalogue = HashMap::from([
            (ModelProfileId::new("8gb"), "Qwen3.5-9B".to_owned()),
            (
                ModelProfileId::new("16gb-qwen4"),
                "Qwen4-35B-A3B".to_owned(),
            ),
        ]);
        for (name, kind, model) in [
            ("8gb", ProfileKind::Light, "Qwen3.5-9B"),
            ("16gb-qwen4", ProfileKind::Standard, "Qwen4-35B-A3B"),
        ] {
            let shown = texts::shown(Lang::Fr, &profile(name, kind), &catalogue).to_string();
            assert_eq!(shown, model);
            assert!(!shown.contains("gb"), "{shown}");
        }
    }
}
