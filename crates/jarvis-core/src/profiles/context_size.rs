//! « Contexte » (`CoreSettings::context_size`): the size each launch of the
//! model server gives a model of the catalogue, and the fall back to 32k
//! when the server does not start above it. A change of the size starts the
//! active profile's server again, through the restart a profile choice uses.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use jarvis_protocol::{
    Bytes, CATALOGUE_CONTEXT, CatalogueModel, ContextSize, Event, Mib, ModelError, ModelHealth,
    ModelProfile, ModelProfileId, NoticeLevel,
};
use tokio::sync::broadcast::error::RecvError;

use super::{Inner, ProfileManager, texts};
use crate::events::EventBus;
use crate::onboarding::policy;

/// What sizes the context of the next launch.
#[derive(Debug, Default)]
pub(super) struct ContextSizing {
    choice: ContextSize,
    /// The card's video memory, `None` while unknown.
    card: Option<Mib>,
    /// The video memory of each model of the built-in catalogue at 32k, and
    /// what each token of context takes. A profile not listed keeps its
    /// `ctxSize`.
    models: HashMap<ModelProfileId, (Mib, Bytes)>,
    /// The size the last launch asked for, whatever it got.
    asked: Option<u32>,
    /// The first load of Jarvis runs: a size chosen meanwhile is launched
    /// after it, rather than cancelling it.
    first_load: bool,
}

impl ProfileManager {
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

    /// Takes `choice`, the one the settings read at start hold, then follows
    /// `settings.changed` on `bus`: a choice that changes the size starts the
    /// server again on the active profile, after the answer under way, which
    /// the model still has to give. Runs until the bus closes; spawned inside
    /// the async runtime, before the model starts.
    pub fn follow_context_size(&self, bus: &EventBus, choice: ContextSize) {
        self.inner.context.lock().choice = choice;
        let mut events = bus.subscribe();
        let manager = self.clone();
        tokio::spawn(async move {
            let mut current = choice;
            let mut answering = None;
            loop {
                match events.recv().await {
                    Ok(envelope) => {
                        if matches!(envelope.event, Event::TurnStarted { .. }) {
                            answering = envelope.turn_id;
                        } else if matches!(envelope.event, Event::TurnEnded { .. })
                            && envelope.turn_id == answering
                        {
                            answering = None;
                            manager.relaunch_for_context().await;
                        } else if let Event::SettingsChanged { settings } = envelope.event
                            && settings.context_size != current
                        {
                            current = settings.context_size;
                            manager.inner.context.lock().choice = current;
                            if answering.is_none() {
                                manager.relaunch_for_context().await;
                            }
                        }
                    }
                    Err(RecvError::Lagged(missed)) => {
                        tracing::warn!(missed, "the context size missed events");
                        // The end of the answer may be among them.
                        answering = None;
                        manager.relaunch_for_context().await;
                    }
                    Err(RecvError::Closed) => return,
                }
            }
        });
    }

    /// Starts the server again when the active profile's size is no longer
    /// the one its last launch asked for. A server not started reads the
    /// choice at its start, as does the next start after a models folder
    /// move; a running switch, or the first load, calls this again once over.
    pub(super) async fn relaunch_for_context(&self) {
        let active = self.inner.state.lock().active.clone();
        let wanted = self.inner.context_of(&active);
        {
            let sizing = self.inner.context.lock();
            if sizing.first_load || sizing.asked.is_none_or(|asked| asked == wanted) {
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
                if active.ctx_size == wanted && !self.inner.switching.load(Ordering::Acquire) =>
            {
                self.inner.context.lock().asked = Some(wanted);
                return;
            }
            ModelHealth::Ready
            | ModelHealth::Degraded { .. }
            | ModelHealth::Starting
            | ModelHealth::Down { .. }
            | ModelHealth::Downloading { .. } => {}
        }
        let inner = Arc::clone(&self.inner);
        let name = active.name.clone();
        if self
            .spawn_switch(async move { inner.restart(active).await })
            .is_err()
        {
            tracing::debug!(profile = %name, "the context size waits for the running switch");
        }
    }
}

impl ProfileManager {
    /// The first load of the model, then the size chosen while it ran.
    pub(super) async fn first_load(&self, profile: &ModelProfile) -> Result<(), ModelError> {
        self.inner.context.lock().first_load = true;
        let launched = self.inner.launch(profile).await;
        self.inner.context.lock().first_load = false;
        let loaded = launched.map(|launched| self.inner.ran(launched));
        self.relaunch_for_context().await;
        loaded
    }
}

impl Inner {
    /// The context `profile` is to be launched with.
    fn context_of(&self, profile: &ModelProfile) -> u32 {
        let sizing = self.context.lock();
        match sizing.models.get(&profile.name) {
            Some(&(model_mib, per_token)) if profile.origin.is_catalogue() => {
                policy::context_size(sizing.choice, model_mib, per_token, sizing.card)
            }
            _ => profile.ctx_size,
        }
    }

    /// Starts the server on `profile` at the size it is to have, and, when it
    /// does not start above 32k, once more at 32k with a notice. Returns the
    /// profile as launched. A cancelled launch is never asked again.
    pub(super) async fn launch(&self, profile: &ModelProfile) -> Result<ModelProfile, ModelError> {
        let size = self.context_of(profile);
        self.context.lock().asked = Some(size);
        let mut sized = ModelProfile {
            ctx_size: size,
            ..profile.clone()
        };
        let large = size > CATALOGUE_CONTEXT;
        self.falling_back.store(large, Ordering::Release);
        if !large {
            self.server.start(&sized).await?;
            return Ok(sized);
        }
        let started = match self.server.start(&sized).await {
            Err(err @ (ModelError::Start(_) | ModelError::NotReady(_))) => {
                tracing::warn!(profile = %profile.name, context = size, error = %err, "starting again at 32k");
                sized.ctx_size = CATALOGUE_CONTEXT;
                let retried = self.server.start(&sized).await;
                match &retried {
                    Ok(()) => self.notify(
                        NoticeLevel::Warning,
                        texts::smaller_context(self.language, &self.named(profile), size),
                    ),
                    // A switch says its own failure. The start of Jarvis
                    // says it here: the health relay is held meanwhile.
                    Err(err)
                        if !matches!(err, ModelError::Cancelled)
                            && !self.switching.load(Ordering::Acquire) =>
                    {
                        self.notify(
                            NoticeLevel::Error,
                            texts::start_failed(self.language, &self.named(profile)),
                        );
                    }
                    Err(_) => {}
                }
                retried
            }
            other => other,
        };
        // Lowered on success only: the health relay, which reads it late,
        // must not say a second time a failure said here.
        if started.is_ok() {
            self.falling_back.store(false, Ordering::Release);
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
