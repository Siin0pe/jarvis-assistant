//! The settings each launch of the model server reads (`LaunchSettings`):
//! « Lecture de l'écran » (ADR-0088) and « Carte graphique » (ADR-0125). A
//! change starts the active profile's server again, through the restart a
//! profile choice uses.

use std::sync::Arc;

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
        let active = self.inner.state.lock().active.clone();
        if self.inner.held(&active)
            || matches!(self.inner.server.health().await, ModelHealth::Stopped)
        {
            return;
        }
        let inner = Arc::clone(&self.inner);
        let name = active.name.clone();
        if self
            .spawn_switch(async move { inner.restart(active).await })
            .is_err()
        {
            // The running switch starts a server itself, with the settings
            // given before it launches.
            tracing::debug!(profile = %name, "no restart for the launch settings: a switch is running");
        }
    }
}
