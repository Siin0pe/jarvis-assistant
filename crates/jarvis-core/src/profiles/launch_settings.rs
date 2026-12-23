//! The settings each launch of the model server reads (`LaunchSettings`):
//! « Lecture de l'écran » (ADR-0088) and « Carte graphique » (ADR-0125). A
//! change starts the active profile's server again, through the restart a
//! profile choice uses.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use jarvis_protocol::{Event, LaunchSettings, ModelHealth};
use tokio::sync::broadcast::error::RecvError;

use super::ProfileManager;
use crate::events::EventBus;

impl ProfileManager {
    /// Gives the server `settings`, those read at start, then follows
    /// `settings.changed` on `bus`: another value starts the server again on
    /// the active profile. Runs until the bus closes; spawned inside the
    /// async runtime, before the model starts.
    pub fn follow_launch_settings(&self, bus: &EventBus, settings: LaunchSettings) {
        self.inner.server.launch_with(settings);
        let mut events = bus.subscribe();
        let manager = self.clone();
        tokio::spawn(async move {
            let mut current = settings;
            loop {
                match events.recv().await {
                    Ok(envelope) => {
                        if let Event::SettingsChanged { settings } = envelope.event {
                            let chosen = LaunchSettings::from(&settings);
                            if chosen != current {
                                current = chosen;
                                manager.launch_with(chosen).await;
                            }
                        }
                    }
                    Err(RecvError::Lagged(missed)) => {
                        tracing::warn!(missed, "the model server's settings missed events");
                    }
                    Err(RecvError::Closed) => return,
                }
            }
        });
    }

    /// Gives the server `settings` and starts it again on the active
    /// profile. A server that is not started reads them at its start: while
    /// Jarvis sleeps, before its model is installed, or stopped.
    pub(crate) async fn launch_with(&self, settings: LaunchSettings) {
        self.inner.server.launch_with(settings);
        self.relaunch().await;
    }

    /// After a switch: starts the server again when its last launch read
    /// other settings than the user's last choice, made while the model
    /// loaded. One restart per change at most, so a launch that fails before
    /// it reads them is not repeated for ever.
    pub(super) async fn relaunch_if_owed(&self) {
        if self.inner.relaunch_owed.swap(false, Ordering::AcqRel)
            && self.inner.server.launched_with_other_settings()
        {
            self.relaunch().await;
        }
    }

    async fn relaunch(&self) {
        let active = self.inner.state.lock().active.clone();
        if self.inner.held(&active)
            || matches!(self.inner.server.health().await, ModelHealth::Stopped)
        {
            return;
        }
        // Said before asking: a switch that ends just after it refuses this
        // one finds it.
        self.inner.relaunch_owed.store(true, Ordering::Release);
        let inner = Arc::clone(&self.inner);
        let name = active.name.clone();
        let started = self.spawn_switch(async move {
            // This launch reads every setting given so far. Taken here, never
            // after `spawn_switch`: a change refused meanwhile owes its own.
            inner.relaunch_owed.swap(false, Ordering::AcqRel);
            inner.restart(active).await;
        });
        if started.is_err() {
            tracing::debug!(profile = %name, "the launch settings wait for the running switch");
        }
    }
}
