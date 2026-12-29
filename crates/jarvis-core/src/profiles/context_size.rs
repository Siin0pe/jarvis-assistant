//! « Contexte » (`CoreSettings::context_size`): the size each launch of the
//! model server gives a model of the catalogue, and the fall back to 32k
//! when the server does not start above it. A change of the size, or of the
//! launch settings (`launch_settings.rs`), starts the
//! active profile's server again, through the restart a profile choice uses.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};

use jarvis_protocol::{
    CATALOGUE_CONTEXT, CatalogueModel, ContextSize, Event, Mib, ModelError, ModelHealth,
    ModelProfile, ModelsFolderMove, NoticeLevel,
};
use tokio::sync::broadcast::error::RecvError;

use super::{Inner, ProfileManager, texts};
use crate::events::EventBus;
use crate::onboarding::policy;
use crate::orchestrator::BetweenAnswers;

impl ProfileManager {
    /// The first load of the model, then the size chosen while it ran. A
    /// failure above 32k, or of a brought model, is said here by name: the
    /// health relay is held meanwhile.
    pub(super) async fn first_load(&self, profile: &ModelProfile) -> Result<(), ModelError> {
        self.inner.context.lock().first_load = true;
        let launched = self.inner.launch(profile).await;
        self.inner.context.lock().first_load = false;
        if launched
            .as_ref()
            .is_err_and(|err| !matches!(err, ModelError::Cancelled))
            && self.inner.says_failure.load(Ordering::Acquire)
        {
            self.inner.notify(
                NoticeLevel::Error,
                texts::start_failed(self.inner.bus.language(), &self.inner.named(profile)),
            );
        }
        let loaded = launched.map(|launched| self.inner.ran(launched));
        self.relaunch_if_changed().await;
        loaded
    }

    /// Gives the manager the models of the built-in catalogue, whose context
    /// « Contexte » chooses. Not for the profiles of `config.toml`: their
    /// `ctxSize` is the user's.
    pub fn size_context_of(&self, models: &[CatalogueModel]) {
        self.inner.context.lock().models = models
            .iter()
            .map(|model| {
                let cost = (model.vram_mib, model.context_bytes_per_token);
                (model.profile.clone(), cost)
            })
            .collect();
    }

    /// Gives the manager the video memory of the card the journey read.
    pub fn card_memory(&self, vram_mib: Option<Mib>) {
        self.inner.context.lock().card = vram_mib;
    }

    /// Makes a change of size, or of the launch settings, wait for its place
    /// between two answers. Without it, the server is started again at once.
    pub fn restart_between_answers(&self, answers: Weak<dyn BetweenAnswers>) {
        self.inner.context.lock().answers = Some(answers);
    }

    /// Takes `choice`, the one the settings read at start hold, then follows
    /// `settings.changed` on `bus`: a choice that changes the size of the
    /// running server starts it again on the active profile, after the answer
    /// under way, which the model still has to give. The launch settings
    /// that wait for the same moments are launched here too. Runs until the bus
    /// closes; spawned inside the async runtime, before the model starts.
    pub fn follow_context_size(&self, bus: &EventBus, choice: ContextSize) {
        self.inner.context.lock().choice = choice;
        let mut events = bus.subscribe();
        let manager = self.clone();
        tokio::spawn(async move {
            let mut answering = None;
            loop {
                match events.recv().await {
                    Ok(envelope) => {
                        if matches!(envelope.event, Event::TurnStarted { .. }) {
                            answering = envelope.turn_id;
                        } else if matches!(envelope.event, Event::TurnEnded { .. }) {
                            manager
                                .inner
                                .context
                                .lock()
                                .ended
                                .clone_from(&envelope.turn_id);
                            // With none followed, its start was among missed
                            // events.
                            if answering.is_none() || envelope.turn_id == answering {
                                answering = None;
                                manager.relaunch_if_changed().await;
                            }
                        } else if let Event::ModelsFolderState { state } = &envelope.event
                            && matches!(
                                state.moving,
                                ModelsFolderMove::Cancelled | ModelsFolderMove::Failed { .. }
                            )
                        {
                            // A choice made during the move was held back.
                            if answering.is_none() {
                                manager.relaunch_if_changed().await;
                            }
                        } else if let Event::SettingsChanged { settings } = envelope.event
                            && settings.context_size != manager.inner.context.lock().choice
                        {
                            manager.inner.context.lock().choice = settings.context_size;
                            if answering.is_none() {
                                manager.relaunch_if_changed().await;
                            }
                        }
                    }
                    Err(RecvError::Lagged(missed)) => {
                        tracing::warn!(missed, "the context size missed events");
                        // The end of the answer may be among them.
                        answering = None;
                        manager.relaunch_if_changed().await;
                    }
                    Err(RecvError::Closed) => return,
                }
            }
        });
    }

    /// Starts the server again, once for them all, when the size of the
    /// active profile or the launch settings (`launch_settings.rs`) are no
    /// longer those of its last launch. A server not started reads them at
    /// its start, as does the next start after a models folder move; a
    /// running switch, the first load, or the end of the answer under way
    /// calls this again once over.
    pub(super) async fn relaunch_if_changed(&self) {
        let active = self.inner.state.lock().active.clone();
        let choice = self.inner.context.lock().choice;
        let wanted = self.inner.context_of(&active);
        let owed = self.inner.owes_relaunch();
        {
            let sizing = self.inner.context.lock();
            let same_size = sizing.asked.is_none_or(|asked| asked == (choice, wanted));
            if sizing.first_load || (same_size && !owed) {
                return;
            }
        }
        if self.inner.held(&active) || self.inner.moving() {
            return;
        }
        match self.inner.server.health().await {
            ModelHealth::Stopped => return,
            // It already runs at this size, after a fall back to 32k.
            ModelHealth::Ready | ModelHealth::Degraded { .. }
                if !owed
                    && active.ctx_size == wanted
                    && !self.inner.switching.load(Ordering::Acquire) =>
            {
                self.inner.context.lock().asked = Some((choice, wanted));
                return;
            }
            ModelHealth::Ready
            | ModelHealth::Degraded { .. }
            | ModelHealth::Starting
            | ModelHealth::Down { .. }
            | ModelHealth::Downloading { .. } => {}
        }
        let manager = self.clone();
        let restart = move || {
            let inner = Arc::clone(&manager.inner);
            let name = active.name.clone();
            if manager
                .spawn_switch(async move {
                    // This launch reads every setting given so far. Taken
                    // here, never after `spawn_switch`: a change refused
                    // meanwhile owes its own.
                    inner.relaunch_owed.swap(false, Ordering::AcqRel);
                    inner.restart(active).await;
                })
                .is_err()
            {
                tracing::debug!(profile = %name, "the restart waits for the running switch");
            }
        };
        let (answers, ended) = {
            let sizing = self.inner.context.lock();
            (sizing.answers.clone(), sizing.ended.clone())
        };
        match answers {
            None => restart(),
            // The orchestrator gone, Jarvis is closing: nothing to restart.
            Some(answers) => {
                if let Some(answers) = answers.upgrade() {
                    answers.between_answers(ended, Box::new(restart)).await;
                }
            }
        }
    }
}

impl Inner {
    /// The context `profile` is to be launched with.
    fn context_of(&self, profile: &ModelProfile) -> u32 {
        let sizing = self.context.lock();
        match sizing.models.get(&profile.name) {
            Some(&(model_mib, per_token)) if profile.origin.is_catalogue() => {
                let card = sizing.card.filter(|_| !sizing.on_processor);
                policy::context_size(sizing.choice, model_mib, per_token, card)
            }
            _ => profile.ctx_size,
        }
    }

    /// Starts the server on `profile` at the size it is to have, and, when it
    /// does not start above 32k, once more at 32k with a notice. Returns the
    /// profile as launched. A cancelled launch is never asked again.
    pub(super) async fn launch(&self, profile: &ModelProfile) -> Result<ModelProfile, ModelError> {
        let choice = self.context.lock().choice;
        let size = self.context_of(profile);
        self.context.lock().asked = Some((choice, size));
        let mut sized = ModelProfile {
            ctx_size: size,
            ..profile.clone()
        };
        let large = size > CATALOGUE_CONTEXT;
        // A brought model may not fit this machine at all: its failure is
        // named by the caller, never only « the model has stopped ».
        let said = large || profile.origin.brought_path().is_some();
        self.says_failure.store(said, Ordering::Release);
        if !large {
            self.server.start(&sized).await?;
            self.says_failure.store(false, Ordering::Release);
            return Ok(sized);
        }
        let started = match self.server.start(&sized).await {
            Err(err @ (ModelError::Start(_) | ModelError::NotReady(_))) => {
                tracing::warn!(profile = %profile.name, context = size, error = %err, "starting again at 32k");
                sized.ctx_size = CATALOGUE_CONTEXT;
                let retried = self.server.start(&sized).await;
                if retried.is_ok() {
                    self.notify(
                        NoticeLevel::Warning,
                        texts::smaller_context(self.bus.language(), &self.named(profile), size),
                    );
                }
                retried
            }
            other => other,
        };
        // Lowered on success only: the health relay, which reads it late,
        // must not say a second time a failure said here.
        if started.is_ok() {
            self.says_failure.store(false, Ordering::Release);
        }
        started.map(|()| sized)
    }

    /// Records the context `launched` runs with, once its server is ready.
    pub(super) fn ran(&self, launched: ModelProfile) {
        let mut state = self.state.lock();
        if state.active.name == launched.name {
            state.active = launched;
        }
    }
}
